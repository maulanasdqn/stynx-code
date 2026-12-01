use stynx_code_types::EngineEvent;

use super::AppState;
use super::tool_summary::get_tool_kind;
use crate::state::{DisplayMessage, MessagePart, ToolUseStatus};

fn get_model_pricing(model: &str) -> (f64, f64) {
    let m = model.to_ascii_lowercase();
    match () {
        _ if m.contains("deepseek-reasoner") || m.contains("deepseek-r1") => (0.55, 2.19),
        _ if m.contains("deepseek") => (0.27, 1.10),
        _ if m.contains("fable") || m.contains("mythos") => (10.0, 50.0),
        _ if m.contains("opus-5-5") => (4.0, 20.0),
        _ if m.contains("opus-5") || m.contains("opus-4-5") || m.contains("opus-4-6") || m.contains("opus-4-7") || m.contains("opus-4-8") => (5.0, 25.0),
        _ if m.contains("opus") => (15.0, 75.0),
        _ if m.contains("haiku-5") => (0.10, 0.50),
        _ if m.contains("haiku-4-5") => (1.0, 5.0),
        _ if m.contains("haiku") => (0.80, 4.0),
        _ if m.contains("sonnet-5") => (2.0, 10.0),
        _ if m.contains("sonnet") => (3.0, 15.0),
        _ if m.contains("gpt-4o-mini") => (0.15, 0.60),
        _ if m.contains("gpt-4o") => (2.50, 10.0),
        _ => (3.0, 15.0),
    }
}

impl AppState {
    pub fn apply_engine_event(&mut self, event: EngineEvent) {
        self.is_pending = false;
        match event {
            EngineEvent::TextDelta(text) => self.apply_text_delta(text),
            EngineEvent::ThinkingDelta(text) => self.apply_thinking_delta(text),
            EngineEvent::ToolStart { name, .. } => self.start_tool(name),
            EngineEvent::ToolInput { json_chunk } => self.append_tool_input(json_chunk),
            EngineEvent::ToolOutput { name, chunk } => self.append_tool_output(name, chunk),
            event @ EngineEvent::ToolResult { .. } => self.apply_tool_result(event),
            EngineEvent::TurnComplete => self.close_turn(),
            EngineEvent::Usage { input_tokens, output_tokens } => self.add_usage(input_tokens, output_tokens),
            EngineEvent::Error(e) => {
                self.is_streaming = false;
                self.conversation.messages.push(DisplayMessage {
                    role: "error".to_string(), content: e,
                    thinking: String::new(), tool_uses: Vec::new(), is_streaming: false, parts: Vec::new(), footer: None,
                });
            }
            EngineEvent::ModeChanged { mode } => {
                self.permission_mode = mode.label().to_string();
            }
            EngineEvent::SubAgentProgress { label, summary } => self.update_sub_agent(label, summary),
            EngineEvent::SubAgentDone { label } => self.remove_sub_agent(label),
            EngineEvent::RetryNotice { attempt, max_attempts, delay_ms, message } => {
                self.toasts.show_warning(format!(
                    "provider busy ({message}) — retry {attempt}/{max_attempts} in {}s",
                    delay_ms / 1000
                ));
            }
            _ => {}
        }
    }

    fn apply_text_delta(&mut self, text: String) {
        self.is_streaming = true;
        let text_break = std::mem::take(&mut self.text_break);
        match self.conversation.messages.last_mut() {
            Some(m) if m.role == "assistant" && m.is_streaming => {
                if text_break && !m.content.trim().is_empty() && !m.content.ends_with("\n\n") {
                    let trimmed = m.content.trim_end_matches('\n').len();
                    m.content.truncate(trimmed);
                    m.content.push_str("\n\n");
                }
                m.content.push_str(&text);
                match m.parts.last_mut() {
                    Some(MessagePart::Text(part)) => part.push_str(&text),
                    _ => m.parts.push(MessagePart::Text(text)),
                }
            }
            _ => self.conversation.messages.push(DisplayMessage {
                role: "assistant".to_string(), content: text.clone(),
                thinking: String::new(), tool_uses: Vec::new(), is_streaming: true, parts: vec![MessagePart::Text(text)], footer: None,
            }),
        }
    }

    fn apply_thinking_delta(&mut self, text: String) {
        self.is_streaming = true;
        self.live_thinking.push_str(&text);
        if !matches!(self.conversation.messages.last(),
            Some(m) if m.role == "assistant" && m.is_streaming)
        {
            self.conversation.messages.push(DisplayMessage {
                role: "assistant".to_string(), content: String::new(),
                thinking: String::new(), tool_uses: Vec::new(), is_streaming: true, parts: Vec::new(), footer: None,
            });
        }
    }

    fn close_turn(&mut self) {
        self.is_streaming = false;
        let tool_summary = self.conversation.messages.last().and_then(|m| {
            if m.role != "assistant" { return None; }
            if m.tool_uses.is_empty() { return None; }
            let parts: Vec<(String, bool)> = m.tool_uses.iter()
                .map(|t| (get_tool_kind(&t.name).to_string(), t.status == ToolUseStatus::Error))
                .collect();
            if parts.is_empty() { None } else { Some(parts) }
        });
        if let Some(m) = self.conversation.messages.last_mut() {
            m.is_streaming = false;
            if !self.live_thinking.is_empty() && m.role == "assistant" {
                if m.thinking.is_empty() {
                    m.thinking = std::mem::take(&mut self.live_thinking);
                } else {
                    m.thinking.push_str(&self.live_thinking);
                    self.live_thinking.clear();
                }
            }
        }
        self.live_thinking.clear();
        if let Some(summary) = tool_summary {
            self.last_summary = Some(summary);
            self.conversation.auto_scroll = true;
        }
    }

    fn add_usage(&mut self, input_tokens: u64, output_tokens: u64) {
        if input_tokens > 0 {
            self.total_input += input_tokens;
            self.last_input_tokens = input_tokens;
        }
        if output_tokens > 0 { self.total_output += output_tokens; }
        let (in_price, out_price) = get_model_pricing(&self.model_name);
        self.total_cost = (self.total_input as f64 * in_price
            + self.total_output as f64 * out_price) / 1_000_000.0;
    }
}

#[cfg(test)]
mod text_break_tests {
    use super::*;

    #[test]
    fn test_text_after_a_tool_starts_a_new_paragraph() {
        let mut state = AppState::new();
        state.apply_engine_event(EngineEvent::TextDelta("Checking the repo.".into()));
        state.apply_engine_event(EngineEvent::ToolStart { name: "read".into(), id: "t1".into() });
        state.apply_engine_event(EngineEvent::TextDelta("README matches.".into()));
        state.apply_engine_event(EngineEvent::TextDelta(" Done.".into()));
        assert_eq!(state.conversation.messages.last().unwrap().content, "Checking the repo.\n\nREADME matches. Done.");
    }

    #[test]
    fn test_parts_keep_text_and_tools_in_stream_order() {
        let mut state = AppState::new();
        state.apply_engine_event(EngineEvent::TextDelta("Looking.".into()));
        state.apply_engine_event(EngineEvent::ToolStart { name: "read".into(), id: "t1".into() });
        state.apply_engine_event(EngineEvent::ToolStart { name: "grep".into(), id: "t2".into() });
        state.apply_engine_event(EngineEvent::TextDelta("Found ".into()));
        state.apply_engine_event(EngineEvent::TextDelta("it.".into()));
        let parts = &state.conversation.messages.last().unwrap().parts;
        assert!(matches!(&parts[..], [
            MessagePart::Text(a), MessagePart::Tool(0), MessagePart::Tool(1), MessagePart::Text(b),
        ] if a == "Looking." && b == "Found it."));
    }
}
