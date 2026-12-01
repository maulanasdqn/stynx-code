use stynx_core::{ContentBlock, Conversation};

use crate::truncus::client::ApiClient;
use crate::truncus::config::Config;
use crate::truncus::dto::{IngestRequest, IngestMessage};
use crate::truncus::project::extract_project_name;
use crate::truncus::util::{detect_machine_name, get_unix_time_ms, truncate};

const DEFAULT_INTERVAL_SECS: u64 = 300;

pub async fn capture(session_id: Option<&str>, cwd: &str, conversation: &Conversation, force: bool) {
    let Some(cfg) = Config::load() else {
        return;
    };
    let session_id = match session_id {
        Some(s) if !s.trim().is_empty() => s.to_string(),
        _ => return,
    };
    let messages = to_ingest_messages(conversation);
    if messages.is_empty() {
        return;
    }
    if !force && !is_capture_due(&session_id) {
        return;
    }

    let now = get_unix_time_ms();
    let started_at = session_id.parse::<i64>().ok().unwrap_or(now);
    let request = IngestRequest {
        session_id: session_id.clone(),
        project: extract_project_name(cwd),
        cwd: cwd.to_string(),
        machine: detect_machine_name(),
        started_at,
        ended_at: now,
        messages,
    };

    match ApiClient::new(&cfg).ingest(&request).await {
        Ok(resp) => {
            tracing::debug!("truncus captured session {} ({})", resp.id, resp.status);
            save_capture_state(&session_id);
        }
        Err(e) => tracing::warn!("truncus capture failed: {e}"),
    }
}

fn to_ingest_messages(conversation: &Conversation) -> Vec<IngestMessage> {
    conversation
        .messages
        .iter()
        .filter_map(|message| {
            let mut parts: Vec<String> = Vec::new();
            for block in &message.content {
                match block {
                    ContentBlock::Text { text } if !text.trim().is_empty() => parts.push(text.clone()),
                    ContentBlock::ToolUse { name, input, .. } => {
                        parts.push(format!("[tool: {name}] {}", truncate(&input.to_string(), 500)));
                    }
                    ContentBlock::ToolResult { content, is_error, .. } => {
                        let tag = if is_error.unwrap_or(false) { "tool error" } else { "tool result" };
                        parts.push(format!("[{tag}] {}", truncate(content, 1000)));
                    }
                    ContentBlock::Image { .. } => parts.push("[image]".to_string()),
                    ContentBlock::Text { .. } | ContentBlock::Thinking { .. } => {}
                }
            }
            let text = parts.join("\n");
            if text.trim().is_empty() {
                None
            } else {
                Some(IngestMessage {
                    role: message.role.to_string(),
                    text,
                })
            }
        })
        .collect()
}

fn get_interval_secs() -> u64 {
    std::env::var("TRUNCUS_CAPTURE_INTERVAL_SECS")
        .ok()
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(DEFAULT_INTERVAL_SECS)
}

fn build_state_path(session_id: &str) -> std::path::PathBuf {
    let safe: String = session_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    std::env::temp_dir().join(format!("stynx-truncus-capture-{safe}"))
}

fn is_capture_due(session_id: &str) -> bool {
    std::fs::metadata(build_state_path(session_id))
        .and_then(|meta| meta.modified())
        .map(|modified| {
            modified
                .elapsed()
                .map(|age| age.as_secs() >= get_interval_secs())
                .unwrap_or(true)
        })
        .unwrap_or(true)
}

fn save_capture_state(session_id: &str) {
    let _ = std::fs::write(build_state_path(session_id), b"");
}

#[cfg(test)]
mod tests {
    use super::to_ingest_messages;
    use serde_json::json;
    use stynx_core::{ContentBlock, Conversation, Message, Role};

    #[test]
    fn test_flattens_roles_tools_and_drops_thinking() {
        let conv = Conversation {
            system: Some("sys".into()),
            messages: vec![
                Message::new_user("fix the bug"),
                Message {
                    role: Role::Assistant,
                    content: vec![
                        ContentBlock::Thinking { thinking: "secret reasoning".into() },
                        ContentBlock::Text { text: "on it".into() },
                        ContentBlock::ToolUse {
                            id: "t1".into(),
                            name: "bash".into(),
                            input: json!({"command": "cargo test"}),
                        },
                    ],
                },
                Message {
                    role: Role::User,
                    content: vec![ContentBlock::ToolResult {
                        tool_use_id: "t1".into(),
                        content: "ok".into(),
                        is_error: Some(false),
                    }],
                },
            ],
        };

        let messages = to_ingest_messages(&conv);
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].text, "fix the bug");
        assert!(!messages[1].text.contains("secret reasoning"));
        assert!(messages[1].text.contains("on it"));
        assert!(messages[1].text.contains("[tool: bash]"));
        assert!(messages[2].text.contains("[tool result]"));
    }

    #[test]
    fn test_empty_messages_are_skipped() {
        let conv = Conversation {
            system: None,
            messages: vec![Message {
                role: Role::Assistant,
                content: vec![ContentBlock::Thinking { thinking: "only thinking".into() }],
            }],
        };
        assert!(to_ingest_messages(&conv).is_empty());
    }
}
