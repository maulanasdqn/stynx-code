use stynx_core::EngineEvent;

use super::AppState;
use super::tool_diff::{build_diff_for, build_excerpt};
use super::tool_summary::{extract_first_line, truncate_text, summarize_tool_input};
use crate::tui::state::{DisplayMessage, DisplayToolUse, MessagePart, ToolUseStatus};

impl AppState {
    pub(super) fn start_tool(&mut self, name: String) {
        self.is_streaming = true;
        self.text_break = true;
        let tool = DisplayToolUse {
            name,
            status: ToolUseStatus::Running,
            output_preview: String::new(),
            input_json: String::new(),
            input_summary: String::new(),
            output_excerpt: Vec::new(),
            diff: Vec::new(),
            sub_progress: Vec::new(),
            live_output: String::new(),
        };
        match self.conversation.messages.last_mut().filter(|m| m.role == "assistant") {
            Some(m) => {
                m.parts.push(MessagePart::Tool(m.tool_uses.len()));
                m.tool_uses.push(tool);
            }
            None => self.conversation.messages.push(DisplayMessage {
                role: "assistant".to_string(), content: String::new(),
                thinking: String::new(), tool_uses: vec![tool], is_streaming: true, parts: vec![MessagePart::Tool(0)], footer: None,
            }),
        }
    }

    pub(super) fn append_tool_input(&mut self, json_chunk: String) {
        if let Some(m) = self.conversation.messages.last_mut() {
            if let Some(t) = m.tool_uses.iter_mut().rev()
                .find(|t| t.status == ToolUseStatus::Running)
            {
                t.input_json.push_str(&json_chunk);
                t.input_summary = summarize_tool_input(&t.name, &t.input_json, &self.cwd);
            }
        }
    }

    pub(super) fn append_tool_output(&mut self, name: String, chunk: String) {
        if let Some(m) = self.conversation.messages.last_mut() {
            if let Some(t) = m.tool_uses.iter_mut().rev()
                .find(|t| t.name == name && t.status == ToolUseStatus::Running)
            {
                t.live_output.push_str(&chunk);
                if t.live_output.len() > 64_000 {
                    let cut = t.live_output.len() - 48_000;
                    t.live_output = t.live_output.split_off(cut);
                }
                let clean = crate::tui::util::strip_ansi(&t.live_output);
                t.output_preview = clean
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("")
                    .chars()
                    .take(80)
                    .collect();
                t.output_excerpt = build_excerpt(&clean, 6, 200);
            }
        }
    }

    pub(super) fn apply_tool_result(&mut self, event: EngineEvent) {
        let EngineEvent::ToolResult { name, output, is_error } = event else {
            return;
        };
        let clean_output = crate::tui::util::strip_ansi(&output);
        let preview_limit = if is_error { 400 } else { 80 };
        if let Some(m) = self.conversation.messages.last_mut() {
            if let Some(t) = m.tool_uses.iter_mut()
                .find(|t| t.name == name && t.status == ToolUseStatus::Running) {
                t.status = if is_error { ToolUseStatus::Error } else { ToolUseStatus::Completed };
                t.output_preview = clean_output.lines().next().unwrap_or("").chars().take(preview_limit).collect();
                if t.input_summary.is_empty() {
                    t.input_summary = summarize_tool_input(&t.name, &t.input_json, &self.cwd);
                }
                t.output_excerpt = build_excerpt(&clean_output, 6, 200);
                if t.name == "file_edit" || t.name == "file_write" {
                    t.diff = build_diff_for(&t.name, &t.input_json);
                }

                append_line_count(t, &clean_output, is_error);
                append_question_answer(t, &clean_output, is_error);
            }
        }
        if is_error {
            log_tool_error(&name, &clean_output);
        }
    }
}

fn log_tool_error(name: &str, clean_output: &str) {
    tracing::error!(tool = %name, output = %clean_output, "tool returned error");
}

fn append_line_count(tool: &mut DisplayToolUse, clean_output: &str, is_error: bool) {
    if matches!(tool.name.as_str(), "read" | "grep" | "glob") && !is_error {
        let n = clean_output.lines().filter(|l| !l.trim().is_empty()).count();
        if n > 0 && !tool.input_summary.contains("(")  {
            let unit = if n == 1 { "line" } else { "lines" };
            tool.input_summary = format!("{}  ({n} {unit})", tool.input_summary);
        }
    }
}

fn append_question_answer(tool: &mut DisplayToolUse, clean_output: &str, is_error: bool) {
    if tool.name == "ask_user_question" && !is_error {
        let answer = extract_first_line(clean_output.trim());
        if !answer.is_empty() {
            tool.input_summary = if tool.input_summary.is_empty() {
                truncate_text(answer, 80)
            } else {
                format!("{} → {}", tool.input_summary, truncate_text(answer, 80))
            };
        }
    }
}
