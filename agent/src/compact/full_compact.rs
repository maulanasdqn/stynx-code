use stynx_core::errors::AppResult;
use stynx_core::{ContentBlock, Conversation, Message, Provider, Role, StreamEvent};
use futures::StreamExt;

use crate::compact::prompt;
use crate::compact::text::truncate_bytes;

const KEEP_SUFFIX: usize = 4;

pub struct FullCompactor;

impl Default for FullCompactor {
    fn default() -> Self {
        Self
    }
}

impl FullCompactor {
    pub fn new() -> Self {
        Self
    }

    pub async fn compact(
        &self,
        conversation: &Conversation,
        provider: &dyn Provider,
    ) -> AppResult<Conversation> {
        let summary_conv = self.build_summary_request(conversation);

        let Some(summary_text) = stream_summary(&summary_conv, provider).await else {
            return Ok(self.truncate_conversation(conversation));
        };

        Ok(build_compacted(conversation, summary_text))
    }

    fn build_summary_request(&self, conversation: &Conversation) -> Conversation {
        let conversation_text = self.build_conversation_text(conversation);

        let conversation_text = if conversation_text.len() > 100_000 {
            format!("{}...\n(truncated)", truncate_bytes(&conversation_text, 100_000))
        } else {
            conversation_text
        };

        let mut summary_conv = Conversation {
            system: Some(prompt::build_compaction_system_prompt()),
            ..Default::default()
        };
        summary_conv.push(Message::new_user(prompt::build_compaction_user_prompt(
            &conversation_text,
        )));
        summary_conv
    }

    fn build_conversation_text(&self, conversation: &Conversation) -> String {
        let mut parts = Vec::new();

        for msg in &conversation.messages {
            let role = match msg.role {
                Role::User => "User",
                Role::Assistant => "Assistant",
            };
            for block in &msg.content {
                match block {
                    ContentBlock::Text { text } => {
                        parts.push(format!("{role}: {text}"));
                    }
                    ContentBlock::ToolUse { name, .. } => {
                        parts.push(format!("{role}: [used tool: {name}]"));
                    }
                    ContentBlock::ToolResult { content, .. } => {
                        parts.push(format!("{role}: [tool result: {}]", truncate_for_preview(content)));
                    }
                    ContentBlock::Thinking { thinking } => {
                        parts.push(format!("{role}: [thinking: {}]", truncate_for_preview(thinking)));
                    }
                    ContentBlock::Image { .. } => {
                        parts.push(format!("{role}: [image]"));
                    }
                }
            }
        }

        parts.join("\n")
    }

    fn truncate_conversation(&self, conversation: &Conversation) -> Conversation {
        let mut compacted = Conversation {
            system: conversation.system.clone(),
            ..Default::default()
        };
        for msg in extract_clean_suffix(&conversation.messages, 6) {
            compacted.push(msg.clone());
        }
        compacted
    }
}

async fn stream_summary(summary_conv: &Conversation, provider: &dyn Provider) -> Option<String> {
    let tools: Vec<serde_json::Value> = vec![];
    let mut summary_text = String::new();

    let idle_timeout = std::time::Duration::from_secs(180);
    let mut stream = match provider.stream(summary_conv, &tools).await {
        Ok(stream) => stream,
        Err(e) => {
            tracing::error!("full compaction failed: {e}");
            return None;
        }
    };
    loop {
        match tokio::time::timeout(idle_timeout, stream.next()).await {
            Ok(Some(StreamEvent::ContentDelta { text })) => summary_text.push_str(&text),
            Ok(Some(_)) => {}
            Ok(None) => return Some(summary_text),
            Err(_) => {
                tracing::warn!("compaction summary stream stalled — using local fallback");
                return None;
            }
        }
    }
}

fn build_compacted(conversation: &Conversation, summary_text: String) -> Conversation {
    let summary_text = if summary_text.is_empty() {
        "Previous conversation context was compacted.".into()
    } else {
        summary_text
    };

    let mut compacted = Conversation {
        system: conversation.system.clone(),
        ..Default::default()
    };
    compacted.push(Message::new_user(format!(
        "[Context from previous conversation]\n{summary_text}"
    )));

    let suffix = extract_clean_suffix(&conversation.messages, KEEP_SUFFIX);
    if let Some(first) = suffix.first()
        && first.role == Role::User
    {
        compacted.push(Message::new_assistant(vec![ContentBlock::Text {
            text: "I understand. I have the context from our previous conversation and will continue from there.".into(),
        }]));
    }
    for msg in suffix {
        compacted.push(msg.clone());
    }
    compacted
}

fn truncate_for_preview(s: &str) -> String {
    if s.len() > 400 {
        format!("{}...", truncate_bytes(s, 400))
    } else {
        s.to_string()
    }
}

fn extract_clean_suffix(messages: &[Message], max: usize) -> &[Message] {
    let mut start = messages.len().saturating_sub(max);
    while start < messages.len() && is_tool_result_user(&messages[start]) {
        start += 1;
    }
    &messages[start..]
}

fn is_tool_result_user(msg: &Message) -> bool {
    msg.role == Role::User
        && msg
            .content
            .iter()
            .any(|b| matches!(b, ContentBlock::ToolResult { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_user_text() -> Message {
        Message::new_user("hello")
    }

    fn build_assistant_tool_use() -> Message {
        Message::new_assistant(vec![ContentBlock::ToolUse {
            id: "t1".into(),
            name: "bash".into(),
            input: serde_json::json!({}),
        }])
    }

    fn build_user_tool_result() -> Message {
        Message {
            role: Role::User,
            content: vec![ContentBlock::ToolResult {
                tool_use_id: "t1".into(),
                content: "ok".into(),
                is_error: None,
            }],
        }
    }

    #[test]
    fn test_suffix_never_starts_with_orphan_tool_result() {
        let messages = vec![
            build_user_text(),
            build_assistant_tool_use(),
            build_user_tool_result(),
            build_assistant_tool_use(),
            build_user_tool_result(),
        ];
        let suffix = extract_clean_suffix(&messages, 3);
        assert_eq!(suffix.len(), 2);
        assert!(matches!(suffix[0].content[0], ContentBlock::ToolUse { .. }));
    }

    #[test]
    fn test_suffix_keeps_clean_window() {
        let messages = vec![build_user_text(), build_assistant_tool_use(), build_user_tool_result(), build_user_text()];
        let suffix = extract_clean_suffix(&messages, 3);
        assert_eq!(suffix.len(), 3);
    }
}
