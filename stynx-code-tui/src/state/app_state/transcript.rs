use stynx_code_types::{ContentBlock, Conversation, EngineEvent, Role};

use super::AppState;
use crate::state::{DisplayMessage, ToolUseStatus};

impl AppState {
    pub fn push_user_message(&mut self, text: impl Into<String>) {
        self.last_summary = None;
        self.conversation.messages.push(DisplayMessage {
            role: "user".to_string(),
            content: text.into(),
            thinking: String::new(),
            tool_uses: Vec::new(),
            is_streaming: false, parts: Vec::new(), footer: None,
        });
        self.conversation.auto_scroll = true;
    }

    pub fn set_turn_footer(&mut self, text: impl Into<String>) {
        let messages = &mut self.conversation.messages;
        let turn_start = messages.iter().rposition(|m| m.role == "user").map_or(0, |i| i + 1);
        match messages[turn_start..].iter_mut().rev().find(|m| m.role == "assistant") {
            Some(m) => m.footer = Some(text.into()),
            None => messages.push(DisplayMessage {
                role: "assistant".to_string(), content: String::new(),
                thinking: String::new(), tool_uses: Vec::new(), is_streaming: false,
                parts: Vec::new(), footer: Some(text.into()),
            }),
        }
    }

    pub fn restore_conversation(&mut self, conversation: &Conversation) {
        let mut replay = AppState::new();
        replay.cwd = self.cwd.clone();
        let mut tool_names: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();

        for msg in &conversation.messages {
            match msg.role {
                Role::User => {
                    for block in &msg.content {
                        if let ContentBlock::ToolResult { tool_use_id, content, is_error } = block {
                            if let Some(name) = tool_names.get(tool_use_id.as_str()) {
                                replay.apply_engine_event(EngineEvent::ToolResult {
                                    name: name.to_string(),
                                    output: content.clone(),
                                    is_error: is_error.unwrap_or(false),
                                });
                            }
                        }
                    }
                    let text = msg.content.iter().filter_map(|b| match b {
                        ContentBlock::Text { text } => Some(text.as_str()),
                        _ => None,
                    }).collect::<Vec<_>>().join("");
                    if !text.is_empty() {
                        replay.apply_engine_event(EngineEvent::TurnComplete);
                        replay.push_user_message(text);
                    }
                }
                Role::Assistant => {
                    for block in &msg.content {
                        match block {
                            ContentBlock::Text { text } if !text.is_empty() => {
                                replay.apply_engine_event(EngineEvent::TextDelta(text.clone()));
                            }
                            ContentBlock::Thinking { thinking } => {
                                replay.apply_engine_event(EngineEvent::ThinkingDelta(thinking.clone()));
                            }
                            ContentBlock::ToolUse { id, name, input } => {
                                tool_names.insert(id, name);
                                replay.apply_engine_event(EngineEvent::ToolStart { name: name.clone(), id: id.clone() });
                                replay.apply_engine_event(EngineEvent::ToolInput { json_chunk: input.to_string() });
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        replay.apply_engine_event(EngineEvent::TurnComplete);

        for tool in replay.conversation.messages.iter_mut().flat_map(|m| m.tool_uses.iter_mut()) {
            if tool.status == ToolUseStatus::Running {
                tool.status = ToolUseStatus::Error;
                tool.output_preview = "no result (interrupted)".to_string();
            }
        }
        self.conversation.messages = replay.conversation.messages;
    }

    pub fn push_system_message(&mut self, text: impl Into<String>) {
        self.conversation.messages.push(DisplayMessage {
            role: "system".to_string(),
            content: text.into(),
            thinking: String::new(),
            tool_uses: Vec::new(),
            is_streaming: false, parts: Vec::new(), footer: None,
        });
        self.conversation.auto_scroll = true;
    }
}

#[cfg(test)]
mod restore_tests;

#[cfg(test)]
mod footer_tests {
    use super::*;

    #[test]
    fn test_a_turn_stopped_before_output_keeps_the_previous_footer() {
        let mut state = AppState::new();
        state.push_user_message("first");
        state.apply_engine_event(EngineEvent::TextDelta("Reply.".into()));
        state.apply_engine_event(EngineEvent::TurnComplete);
        state.set_turn_footer("first footer");
        state.push_user_message("second");
        state.set_turn_footer("interrupted");

        let messages = &state.conversation.messages;
        assert_eq!(messages[1].footer.as_deref(), Some("first footer"));
        assert_eq!(messages.last().unwrap().role, "assistant");
        assert_eq!(messages.last().unwrap().footer.as_deref(), Some("interrupted"));
    }
}
