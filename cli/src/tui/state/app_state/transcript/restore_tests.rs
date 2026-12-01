use super::*;
use crate::tui::state::MessagePart;
use crate::tui::state::app_state::tool_summary::summarize_tool_input;
use stynx_core::Message;

fn build_two_read_conversation() -> Conversation {
    Conversation {
        system: None,
        messages: vec![
            Message::new_user("fix it"),
            Message::new_assistant(vec![
                ContentBlock::Text { text: "Looking.".into() },
                ContentBlock::ToolUse {
                    id: "t1".into(),
                    name: "read".into(),
                    input: serde_json::json!({ "file_path": "/work/proj/src/a.rs" }),
                },
                ContentBlock::ToolUse {
                    id: "t2".into(),
                    name: "read".into(),
                    input: serde_json::json!({ "file_path": "/work/proj/src/gone.rs" }),
                },
            ]),
            Message {
                role: Role::User,
                content: vec![
                    ContentBlock::ToolResult { tool_use_id: "t1".into(), content: "fn a() {}".into(), is_error: None },
                    ContentBlock::ToolResult { tool_use_id: "t2".into(), content: "not found".into(), is_error: Some(true) },
                ],
            },
            Message::new_assistant(vec![ContentBlock::Text { text: "Done.".into() }]),
        ],
    }
}

#[test]
fn test_restored_session_keeps_tool_rows_in_one_turn() {
    let cwd = "/work/proj";
    let conversation = build_two_read_conversation();

    let mut state = AppState::new();
    state.cwd = cwd.into();
    state.restore_conversation(&conversation);

    let messages = &state.conversation.messages;
    assert_eq!(messages.len(), 2);
    let turn = &messages[1];
    assert!(!turn.is_streaming);
    assert_eq!(turn.tool_uses.len(), 2);
    assert_eq!(turn.tool_uses[0].status, ToolUseStatus::Completed);
    assert_eq!(turn.tool_uses[0].input_summary, "src/a.rs  (1 line)");
    assert_eq!(turn.tool_uses[1].status, ToolUseStatus::Error);
    assert!(matches!(&turn.parts[..], [
        MessagePart::Text(a), MessagePart::Tool(0), MessagePart::Tool(1), MessagePart::Text(b),
    ] if a == "Looking." && b == "Done."));
}

#[test]
fn test_a_tool_without_a_saved_result_is_not_left_running() {
    let conversation = Conversation {
        system: None,
        messages: vec![
            Message::new_user("run it"),
            Message::new_assistant(vec![ContentBlock::ToolUse {
                id: "t1".into(),
                name: "bash".into(),
                input: serde_json::json!({ "command": "sleep 100" }),
            }]),
        ],
    };
    let mut state = AppState::new();
    state.restore_conversation(&conversation);
    assert_eq!(state.conversation.messages[1].tool_uses[0].status, ToolUseStatus::Error);
}

#[test]
fn test_paths_outside_cwd_stay_absolute() {
    let json = r#"{"file_path":"/work/project-b/x.rs"}"#;
    assert_eq!(summarize_tool_input("read", json, "/work/project"), "/work/project-b/x.rs");
    assert_eq!(summarize_tool_input("read", r#"{"file_path":"/work/project/x.rs"}"#, "/work/project"), "x.rs");
}
