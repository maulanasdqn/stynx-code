use std::sync::atomic::Ordering;

use crate::auth::Credential;
use stynx_core::errors::{AppError, AppResult};
use stynx_core::{Conversation, Provider, StreamEvent};
use futures::stream::BoxStream;
use futures::StreamExt;
use reqwest::{RequestBuilder, Response};
use serde_json::Value;

use crate::infrastructure::http_retry::send_with_retry;
use crate::infrastructure::request_builder::build_request_body;
use crate::infrastructure::sse_parser::{parse_sse_block, parse_sse_event};
use super::{
    AnthropicProvider, LONG_CONTEXT_BETA_HEADER, EFFORT_BETA_HEADER, OAUTH_BETA_HEADER,
    is_native_1m, split_context_suffix,
};

#[async_trait::async_trait]
impl Provider for AnthropicProvider {
    fn model_name(&self) -> String { self.effective_model() }
    fn context_window(&self) -> u64 {
        let model = self.effective_model();
        if split_context_suffix(&model).1 || is_native_1m(&model) { 1_000_000 } else { 200_000 }
    }
    fn set_model(&self, model: &str) { AnthropicProvider::set_model(self, model); }
    fn set_max_tokens(&self, n: u32) { AnthropicProvider::set_max_tokens(self, n); }
    fn set_thinking_budget(&self, budget: u32) { AnthropicProvider::set_thinking_budget(self, budget); }
    fn set_effort(&self, level: &str) { AnthropicProvider::set_effort(self, level); }
    fn clear_effort(&self) { AnthropicProvider::clear_effort(self); }
    fn get_effort(&self) -> Option<String> { AnthropicProvider::get_effort(self) }
    fn toggle_thinking(&self) -> bool { AnthropicProvider::toggle_thinking(self) }

    async fn stream(
        &self,
        conversation: &Conversation,
        tools: &[Value],
    ) -> AppResult<BoxStream<'static, StreamEvent>> {
        let credential = self.active_credential().await;
        let base_url = credential.base_url();
        let model_display = self.effective_model();
        let thinking = self.thinking.load(Ordering::Relaxed);
        let max_tokens = self.max_tokens.load(Ordering::Relaxed);
        let thinking_budget = *self.thinking_budget.lock().unwrap();
        let effort = self.effort.lock().unwrap().clone();
        let (api_model, long_context) = split_context_suffix(&model_display);
        let body = build_request_body(&credential, api_model, conversation, tools, thinking, max_tokens, thinking_budget, effort.as_deref());

        let options = RequestOptions {
            base_url,
            model_display: &model_display,
            is_thinking: thinking,
            has_effort: effort.is_some(),
            is_long_context: long_context,
        };
        let request = self.build_request(&credential, &options);

        let response = send_with_retry(request.json(&body), "anthropic").await?;

        let status = response.status();
        if !status.is_success() {
            return Err(read_api_error(response).await);
        }

        Ok(build_event_stream(response))
    }
}

struct RequestOptions<'a> {
    base_url: &'a str,
    model_display: &'a str,
    is_thinking: bool,
    has_effort: bool,
    is_long_context: bool,
}

impl AnthropicProvider {
    fn build_request(&self, credential: &Credential, options: &RequestOptions) -> RequestBuilder {
        match credential {
            Credential::ClaudeCodeOAuth { access_token, .. } | Credential::AuthToken { token: access_token, .. } => {
                self.build_oauth_request(access_token, options)
            }
            Credential::ApiKey { api_key, .. } => self.build_api_key_request(api_key, options),
        }
    }

    fn build_oauth_request(&self, access_token: &str, options: &RequestOptions) -> RequestBuilder {
        let base_url = options.base_url;
        let url = format!("{base_url}/v1/messages?beta=true");
        tracing::debug!(model = %options.model_display, url = %url, "sending OAuth request");

        let beta = append_beta_headers(OAUTH_BETA_HEADER.to_string(), options);

        self.client
            .post(&url)
            .header("Authorization", format!("Bearer {access_token}"))
            .header("anthropic-version", "2023-06-01")
            .header("anthropic-beta", beta)
            .header("anthropic-dangerous-direct-browser-access", "true")
            .header("User-Agent", "claude-cli/2.1.87 (external, cli)")
            .header("x-app", "cli")
            .header("content-type", "application/json")
    }

    fn build_api_key_request(&self, api_key: &str, options: &RequestOptions) -> RequestBuilder {
        let base_url = options.base_url;
        let url = format!("{base_url}/v1/messages");
        tracing::debug!(model = %options.model_display, url = %url, "sending API key request");

        let rb = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {api_key}"))
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json");

        let beta = if options.is_thinking {
            "prompt-caching-2024-07-31,interleaved-thinking-2025-05-14".to_string()
        } else {
            "prompt-caching-2024-07-31".to_string()
        };
        rb.header("anthropic-beta", append_beta_headers(beta, options))
    }
}

fn append_beta_headers(mut beta: String, options: &RequestOptions) -> String {
    if options.has_effort {
        beta.push(',');
        beta.push_str(EFFORT_BETA_HEADER);
    }
    if options.is_long_context {
        beta.push(',');
        beta.push_str(LONG_CONTEXT_BETA_HEADER);
    }
    beta
}

async fn read_api_error(response: Response) -> AppError {
    let status = response.status();
    let retry_after = response.headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let body = response
        .text()
        .await
        .unwrap_or_else(|_| "failed to read body".into());
    let prefix = if status.as_u16() == 429 {
        let ms = retry_after.as_deref()
            .and_then(|v| v.parse::<f64>().ok())
            .map(|s| (s * 1000.0) as u64)
            .unwrap_or(60_000);
        format!("[retry_after_ms={ms}] ")
    } else {
        String::new()
    };
    AppError::Provider(format!(
        "{prefix}API returned {status}: {body}"
    ))
}

fn build_event_stream(response: Response) -> BoxStream<'static, StreamEvent> {
    let byte_stream = response.bytes_stream();

    let event_stream = byte_stream
        .scan(String::new(), |buf, chunk| {
            let events: Vec<StreamEvent> = match chunk {
                Err(e) => vec![StreamEvent::Error { message: e.to_string() }],
                Ok(bytes) => parse_buffered_blocks(buf, &bytes),
            };
            async move { Some(events) }
        })
        .flat_map(futures::stream::iter);

    Box::pin(event_stream)
}

fn parse_buffered_blocks(buf: &mut String, bytes: &[u8]) -> Vec<StreamEvent> {
    buf.push_str(&String::from_utf8_lossy(bytes));
    let mut events = Vec::new();
    while let Some(pos) = buf.find("\n\n") {
        let block = buf[..pos].to_string();
        *buf = buf[pos + 2..].to_string();
        if let Some((et, d)) = parse_sse_block(&block) {
            events.extend(parse_sse_event(&et, &d));
        }
    }
    events
}
