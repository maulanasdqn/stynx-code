use stynx_core::Conversation;

use super::OpenAiProvider;
use crate::catalog::Dialect;

fn build_provider(dialect: Dialect) -> OpenAiProvider {
    OpenAiProvider::new("test", "https://example.com/v1/", "", "model-a").with_dialect(dialect)
}

#[test]
fn test_standard_dialect_sends_max_tokens_and_usage_option() {
    let body = build_provider(Dialect::STANDARD).build_body(&Conversation::default(), &[]);
    assert_eq!(body["model"], "model-a");
    assert_eq!(body["max_tokens"], 4096);
    assert_eq!(body["stream_options"]["include_usage"], true);
    assert!(body.get("tools").is_none());
}

#[test]
fn test_openai_dialect_sends_max_completion_tokens() {
    let body = build_provider(Dialect::OPENAI).build_body(&Conversation::default(), &[]);
    assert!(body.get("max_tokens").is_none());
    assert_eq!(body["max_completion_tokens"], 16384);
}

#[test]
fn test_strict_dialect_omits_the_usage_option() {
    let body = build_provider(Dialect::STRICT).build_body(&Conversation::default(), &[]);
    assert!(body.get("stream_options").is_none());
}

#[test]
fn test_auth_header_follows_the_dialect() {
    let client = reqwest::Client::new();
    let keyed = OpenAiProvider::new("test", "https://example.com/v1", "secret", "m");
    let bearer = keyed.apply_auth_header(client.get("https://example.com")).build().expect("the test request builds");
    assert_eq!(bearer.headers()["authorization"], "Bearer secret");
    let azure = OpenAiProvider::new("test", "https://example.com/v1", "secret", "m").with_dialect(Dialect::AZURE);
    let api_key = azure.apply_auth_header(client.get("https://example.com")).build().expect("the test request builds");
    assert_eq!(api_key.headers()["api-key"], "secret");
    let keyless = build_provider(Dialect::STANDARD).apply_auth_header(client.get("https://example.com")).build().expect("the test request builds");
    assert!(keyless.headers().get("authorization").is_none());
}
