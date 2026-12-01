use std::sync::Mutex;

use stynx_code_errors::{AppError, AppResult};
use stynx_code_types::{Conversation, Provider, StreamEvent};
use futures::StreamExt;
use futures::stream::BoxStream;
use reqwest::Client;
use serde_json::{Value, json};

use crate::infrastructure::http_retry::send_with_retry;

mod message_translation;
mod stream_chunk;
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
    max_tokens: u32,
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
            max_tokens: 4096,
        }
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
        let messages = translate_messages(conversation);
        let translated_tools = translate_tools(tools);

        let mut body = json!({
            "model": model,
            "messages": messages,
            "stream": true,
            "stream_options": { "include_usage": true },
            "max_tokens": self.max_tokens,
        });
        if !translated_tools.is_empty() {
            body["tools"] = Value::Array(translated_tools);
        }

        let url = format!("{}/chat/completions", self.base_url);
        tracing::debug!(provider = %self.label, model = %model, url = %url, "sending OpenAI-compat request");

        let request = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("content-type", "application/json")
            .json(&body);
        let response = send_with_retry(request, &self.label).await?;

        let status = response.status();
        if !status.is_success() {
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
            return Err(AppError::Provider(format!(
                "{prefix}{} returned {status}: {text}",
                self.label
            )));
        }

        let byte_stream = response.bytes_stream();
        let event_stream = byte_stream
            .scan(
                (String::new(), Vec::<StreamingToolCall>::new()),
                |state, chunk| {
                    let (buf, tool_calls) = state;
                    let events: Vec<StreamEvent> = match chunk {
                        Err(e) => vec![StreamEvent::Error { message: e.to_string() }],
                        Ok(bytes) => {
                            buf.push_str(&String::from_utf8_lossy(&bytes));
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
                    };
                    async move { Some(events) }
                },
            )
            .flat_map(futures::stream::iter);

        Ok(Box::pin(event_stream))
    }
}
