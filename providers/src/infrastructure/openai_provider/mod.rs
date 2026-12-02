use std::sync::Mutex;

use stynx_core::errors::{AppError, AppResult};
use stynx_core::{Conversation, Provider, StreamEvent};
use futures::StreamExt;
use futures::stream::BoxStream;
use reqwest::{Client, Response};
use serde_json::{Value, json};

use crate::catalog::{AuthHeader, Dialect, TokenLimitField};
use crate::infrastructure::http_retry::send_with_retry;

mod message_translation;
mod stream_chunk;
#[cfg(test)]
mod tests;
mod tool_schema;

use message_translation::translate_messages;
use stream_chunk::{StreamingToolCall, translate_chunk};
use tool_schema::translate_tools;

pub struct OpenAiProvider {
    client: Client,
    base_url: String,
    api_key: String,
    model: Mutex<String>,
    label: String,
    dialect: Dialect,
}

impl OpenAiProvider {
    pub fn new(
        label: impl Into<String>,
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        let client = Client::builder()
            .connect_timeout(std::time::Duration::from_secs(30))
            .pool_idle_timeout(std::time::Duration::from_secs(90))
            .tcp_keepalive(std::time::Duration::from_secs(60))
            .read_timeout(std::time::Duration::from_secs(180))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_key: api_key.into(),
            model: Mutex::new(model.into()),
            label: label.into(),
            dialect: Dialect::STANDARD,
        }
    }

    pub fn with_dialect(mut self, dialect: Dialect) -> Self {
        self.dialect = dialect;
        self
    }

    pub fn new_deepseek(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self::new("deepseek", "https://api.deepseek.com/v1", api_key, model)
    }

    pub fn set_model(&self, model: &str) {
        if let Ok(mut m) = self.model.lock() {
            *m = model.to_string();
        }
    }

    pub fn model_name(&self) -> String {
        self.model.lock().map(|m| m.clone()).unwrap_or_default()
    }

    pub fn label(&self) -> &str {
        &self.label
    }
}

#[async_trait::async_trait]
impl Provider for OpenAiProvider {
    fn model_name(&self) -> String {
        self.model.lock().map(|m| m.clone()).unwrap_or_default()
    }

    fn set_model(&self, model: &str) {
        if let Ok(mut m) = self.model.lock() {
            *m = model.to_string();
        }
    }

    async fn stream(
        &self,
        conversation: &Conversation,
        tools: &[Value],
    ) -> AppResult<BoxStream<'static, StreamEvent>> {
        let model = self.model_name();
        let body = self.build_body(conversation, tools);
        let url = format!("{}/chat/completions", self.base_url);
        tracing::debug!(provider = %self.label, model = %model, url = %url, "sending OpenAI-compat request");

        let request = self.apply_auth_header(self.client.post(&url)).header("content-type", "application/json").json(&body);
        let response = send_with_retry(request, &self.label).await?;

        let status = response.status();
        if !status.is_success() {
            return Err(self.read_api_error(response).await);
        }

        Ok(build_event_stream(response))
    }
}

impl OpenAiProvider {
    fn build_body(&self, conversation: &Conversation, tools: &[Value]) -> Value {
        let model = self.model_name();
        let messages = translate_messages(conversation);
        let tools = translate_tools(tools);
        let limit_field = match self.dialect.token_limit_field {
            TokenLimitField::MaxTokens => "max_tokens",
            TokenLimitField::MaxCompletionTokens => "max_completion_tokens",
        };
        let mut body = json!({ "model": model, "messages": messages, "stream": true });
        body[limit_field] = self.dialect.max_output_tokens.into();
        if self.dialect.has_usage_option {
            body["stream_options"] = json!({ "include_usage": true });
        }
        if !tools.is_empty() {
            body["tools"] = Value::Array(tools);
        }
        body
    }

    fn apply_auth_header(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if self.api_key.is_empty() {
            return request;
        }
        match self.dialect.auth_header {
            AuthHeader::Bearer => request.bearer_auth(&self.api_key),
            AuthHeader::ApiKey => request.header("api-key", &self.api_key),
        }
    }

    async fn read_api_error(&self, response: Response) -> AppError {
        let status = response.status();
        let retry_after = response.headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let text = response.text().await.unwrap_or_else(|_| "failed to read body".into());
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
            "{prefix}{} returned {status}: {text}",
            self.label
        ))
    }
}

fn build_event_stream(response: Response) -> BoxStream<'static, StreamEvent> {
    let byte_stream = response.bytes_stream();
    let event_stream = byte_stream
        .scan(
            (String::new(), Vec::<StreamingToolCall>::new()),
            |state, chunk| {
                let (buf, tool_calls) = state;
                let events: Vec<StreamEvent> = match chunk {
                    Err(e) => vec![StreamEvent::Error { message: e.to_string() }],
                    Ok(bytes) => parse_buffered_lines(buf, tool_calls, &bytes),
                };
                async move { Some(events) }
            },
        )
        .flat_map(futures::stream::iter);

    Box::pin(event_stream)
}

fn parse_buffered_lines(
    buf: &mut String,
    tool_calls: &mut Vec<StreamingToolCall>,
    bytes: &[u8],
) -> Vec<StreamEvent> {
    buf.push_str(&String::from_utf8_lossy(bytes));
    let mut events = Vec::new();
    while let Some(pos) = buf.find('\n') {
        let line = buf[..pos].trim_end_matches('\r').to_string();
        *buf = buf[pos + 1..].to_string();
        let Some(data) = line.strip_prefix("data: ") else {
            continue;
        };
        let payload = data.trim();
        if payload == "[DONE]" {
            continue;
        }
        let Ok(parsed) = serde_json::from_str::<Value>(payload) else {
            continue;
        };
        translate_chunk(&parsed, tool_calls, &mut events);
    }
    events
}
