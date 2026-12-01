use gpui_kit::Context;
use stynx_agent::permission::PromptChoice;

use crate::domain::ui_event::UiEvent;
use crate::state::qa::{self, QaQuestion};

use super::tool_cards::{TOOL_DETAIL_CHARS, truncate_front};
use super::{ChatState, FeedItem, FeedKind, StreamKind};

#[derive(Clone, Debug)]
pub struct PermissionPrompt {
    pub id: u64,
    pub tool_name: String,
    pub description: String,
}

#[derive(Clone, Debug)]
pub struct QuestionPrompt {
    pub id: u64,
    pub question: String,
    pub qa: Option<Vec<QaQuestion>>,
}

impl ChatState {
    pub fn permission(&self) -> Option<&PermissionPrompt> {
        self.permission.as_ref()
    }

    pub fn question(&self) -> Option<&QuestionPrompt> {
        self.question.as_ref()
    }

    pub fn awaiting_first_token(&self) -> bool {
        self.streaming
            && self.permission.is_none()
            && self.question.is_none()
            && !matches!(
                self.feed.last().map(|item| &item.kind),
                Some(FeedKind::Assistant { text } | FeedKind::Thinking { text }) if !text.is_empty()
            )
    }

    pub(super) fn apply_event(&mut self, event: UiEvent, cx: &mut Context<Self>) {
        self.reset_overload_status(&event, cx);
        match event {
            UiEvent::TextDelta { text } => self.append_delta(StreamKind::Assistant, &text),
            UiEvent::ThinkingDelta { text } => self.append_delta(StreamKind::Thinking, &text),
            UiEvent::ToolStart { name, id } => self.start_tool(name, id),
            UiEvent::ToolInput { json_chunk } => self.append_tool_input(&json_chunk),
            UiEvent::ToolOutput { name, chunk } => self.append_tool_output(&name, &chunk),
            UiEvent::ToolResult { name, output, is_error } => {
                self.finish_tool(&name, &output, is_error, cx)
            }
            UiEvent::Usage { input_tokens, output_tokens } => {
                self.tokens = (input_tokens, output_tokens)
            }
            UiEvent::PermissionRequest { id, tool_name, description } => {
                self.permission = Some(PermissionPrompt { id, tool_name, description })
            }
            UiEvent::AskUserRequest { id, question } => {
                let qa = qa::parse(&question);
                self.question = Some(QuestionPrompt { id, question, qa });
            }
            UiEvent::WorkspaceMessageRequest { id, .. } => self.respond_workspace_message(id, cx),
            UiEvent::RetryNotice { attempt, max_attempts, delay_ms, .. } => {
                self.set_status(format_retry_status(attempt, max_attempts, delay_ms), cx)
            }
            UiEvent::Error { message } => self.push_stream_error(message),
            UiEvent::Compacted { original_turns } => self.push_compact(original_turns),
            UiEvent::ModeChanged { mode } => {
                self.app.update(cx, |app, cx| app.on_mode_changed(&mode, cx))
            }
            UiEvent::Idle => self.on_idle(cx),
            UiEvent::TurnComplete
            | UiEvent::HookOutput { .. }
            | UiEvent::SubAgentProgress { .. }
            | UiEvent::SubAgentDone { .. } => {}
        }
    }

    fn reset_overload_status(&self, event: &UiEvent, cx: &mut Context<Self>) {
        if !matches!(event, UiEvent::RetryNotice { .. })
            && self.app.read(cx).status().starts_with("Overloaded")
        {
            self.set_status("Thinking…", cx);
        }
    }

    fn append_tool_output(&mut self, name: &str, chunk: &str) {
        self.update_tool(name, |tool| {
            tool.detail.push_str(chunk);
            truncate_front(&mut tool.detail, TOOL_DETAIL_CHARS);
        });
    }

    fn respond_workspace_message(&self, id: u64, cx: &mut Context<Self>) {
        if let Some(session) = self.app.read(cx).session() {
            session.respond_workspace_message(
                id,
                "(workspace routing is not available in the desktop app yet)".into(),
            );
        }
    }

    fn push_stream_error(&mut self, message: String) {
        self.stream_kind = None;
        let id = self.next_id();
        self.feed.push(FeedItem { id, kind: FeedKind::Assistant { text: format!("⚠️ {message}") } });
    }

    fn push_compact(&mut self, original_turns: u32) {
        self.stream_kind = None;
        let id = self.next_id();
        self.feed.push(FeedItem { id, kind: FeedKind::Compact { original_turns } });
    }

    pub(super) fn on_idle(&mut self, cx: &mut Context<Self>) {
        self.streaming = false;
        self.stream_kind = None;
        if self.app.read(cx).status() == "Thinking…" {
            self.set_status("Ready", cx);
        }
        self.app.update(cx, |app, cx| app.refresh_sessions(cx));
        self.drain_queue(cx);
    }

    fn append_delta(&mut self, kind: StreamKind, delta: &str) {
        if self.stream_kind == Some(kind)
            && let Some(last) = self.feed.last_mut()
        {
            match (&mut last.kind, kind) {
                (FeedKind::Assistant { text }, StreamKind::Assistant)
                | (FeedKind::Thinking { text }, StreamKind::Thinking) => {
                    text.push_str(delta);
                    return;
                }
                _ => {}
            }
        }
        if delta.trim().is_empty() {
            return;
        }
        self.stream_kind = Some(kind);
        let id = self.next_id();
        let text = delta.to_string();
        let kind = match kind {
            StreamKind::Assistant => FeedKind::Assistant { text },
            StreamKind::Thinking => FeedKind::Thinking { text },
        };
        self.feed.push(FeedItem { id, kind });
    }

    pub fn respond_permission(&mut self, choice: PromptChoice, cx: &mut Context<Self>) {
        let Some(prompt) = self.permission.take() else { return };
        if let Some(session) = self.app.read(cx).session() {
            session.respond_permission(prompt.id, choice);
        }
        cx.notify();
    }

    pub fn respond_question(&mut self, answer: Option<String>, cx: &mut Context<Self>) {
        let Some(prompt) = self.question.take() else { return };
        if let Some(session) = self.app.read(cx).session() {
            session.respond_ask_user(prompt.id, answer);
        }
        cx.notify();
    }
}

fn format_retry_status(attempt: u32, max_attempts: u32, delay_ms: u64) -> String {
    format!(
        "Overloaded — retry {attempt}/{max_attempts} in {}s",
        (delay_ms as f64 / 1000.0).round()
    )
}
