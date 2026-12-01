use super::*;
use stynx_code_types::{Conversation, Message, ContentBlock, Role};

fn build_api_key_credential() -> Credential {
    Credential::ApiKey {
        api_key: "test-key".into(),
        base_url: "https://api.anthropic.com".into(),
    }
}

fn build_simple_conversation() -> Conversation {
    Conversation {
        system: Some("You are helpful.".into()),
        messages: vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text { text: "hello".into() }],
        }],
    }
}

#[test]
fn test_effort_sets_output_config() {
    let body = build_request_body(
        &build_api_key_credential(), "claude-sonnet-4-6", &build_simple_conversation(),
        &[], false, 4096, None, Some("high"),
    );
    assert_eq!(body["output_config"]["effort"], "high");
}

#[test]
fn test_effort_max_sets_output_config() {
    let body = build_request_body(
        &build_api_key_credential(), "claude-opus-4-6", &build_simple_conversation(),
        &[], true, 64000, None, Some("max"),
    );
    assert_eq!(body["output_config"]["effort"], "max");

    assert_eq!(body["thinking"]["type"], "adaptive");
}

#[test]
fn test_no_effort_omits_output_config() {
    let body = build_request_body(
        &build_api_key_credential(), "claude-sonnet-4-6", &build_simple_conversation(),
        &[], false, 4096, None, None,
    );
    assert!(body.get("output_config").is_none());
}

#[test]
fn test_adaptive_thinking_for_opus() {
    let body = build_request_body(
        &build_api_key_credential(), "claude-opus-4-6", &build_simple_conversation(),
        &[], true, 16000, None, None,
    );
    assert_eq!(body["thinking"]["type"], "adaptive");
    assert!(body["thinking"].get("budget_tokens").is_none());
}

#[test]
fn test_adaptive_thinking_for_sonnet_4_6() {
    let body = build_request_body(
        &build_api_key_credential(), "claude-sonnet-4-6", &build_simple_conversation(),
        &[], true, 16000, None, None,
    );
    assert_eq!(body["thinking"]["type"], "adaptive");
}

#[test]
fn test_adaptive_thinking_for_current_models() {
    for model in ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5", "claude-fable-5-1", "claude-opus-4-8"] {
        let body = build_request_body(
            &build_api_key_credential(), model, &build_simple_conversation(),
            &[], true, 16000, Some(10000), None,
        );
        assert_eq!(body["thinking"]["type"], "adaptive", "{model}");
        assert!(body["thinking"].get("budget_tokens").is_none(), "{model}");
    }
}

#[test]
fn test_budget_thinking_for_older_model() {
    let body = build_request_body(
        &build_api_key_credential(), "claude-haiku-4-5-20251001", &build_simple_conversation(),
        &[], true, 16000, None, None,
    );
    assert_eq!(body["thinking"]["type"], "enabled");
    assert_eq!(body["thinking"]["budget_tokens"], 5000);
}

#[test]
fn test_custom_thinking_budget() {
    let body = build_request_body(
        &build_api_key_credential(), "claude-haiku-4-5-20251001", &build_simple_conversation(),
        &[], true, 4096, Some(10000), None,
    );
    assert_eq!(body["thinking"]["type"], "enabled");

    assert_eq!(body["thinking"]["budget_tokens"], 10000);
    assert_eq!(body["max_tokens"], 26384);
}

#[test]
fn test_thinking_disabled_no_thinking_block() {
    let body = build_request_body(
        &build_api_key_credential(), "claude-opus-4-6", &build_simple_conversation(),
        &[], false, 4096, None, None,
    );
    assert!(body.get("thinking").is_none());
}
