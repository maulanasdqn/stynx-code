use std::time::Duration;

use serde_json::Value;
use crate::compact::{FullCompactor, MicroCompactor, estimate_conversation_tokens};
use stynx_core::errors::{AppError, AppResult};
use stynx_core::{ContentBlock, Conversation, StopReason};

use crate::engine::application::retry::{MAX_ATTEMPTS, is_retryable, retry_delay, truncate_error};
use crate::engine::application::stream_reader::read_stream;
use crate::engine::domain::EngineEvent;
use super::TurnRunner;

impl<F> TurnRunner<'_, F>
where
    F: FnMut(EngineEvent) + Send,
{
    pub(super) async fn compact_if_large(&mut self, conversation: &mut Conversation) -> AppResult<()> {
        let limit = self.engine.provider.context_window();
        let mut estimated = if self.last_input_tokens > 0 {
            self.last_input_tokens
        } else {
            estimate_conversation_tokens(conversation)
        };
        if estimated > limit * 70 / 100 && conversation.messages.len() > 2 {
            *conversation = MicroCompactor::default().compact_conversation(conversation);
            estimated = estimate_conversation_tokens(conversation);
            if estimated > limit * 85 / 100 {
                let original_turns = conversation.messages.len();
                *conversation = FullCompactor::new()
                    .compact(conversation, self.engine.provider.as_ref())
                    .await?;
                (self.on_event)(EngineEvent::Compacted { original_turns });
            }
            self.last_input_tokens = 0;
        }
        Ok(())
    }

    pub(super) async fn fetch_reply(
        &mut self,
        conversation: &Conversation,
        tools: &[Value],
    ) -> AppResult<(Vec<ContentBlock>, StopReason)> {
        let mut attempts = 0u32;
        loop {
            let mut stream = match self.engine.provider.stream(conversation, tools).await {
                Ok(stream) => stream,
                Err(error) if attempts < MAX_ATTEMPTS && is_retryable(&error.to_string()) => {
                    attempts += 1;
                    self.wait_after_provider_error(attempts, &error.to_string()).await;
                    continue;
                }
                Err(error) => return Err(error),
            };

            let (blocks, stop_reason, input_tokens, stream_error) =
                read_stream(&mut stream, &mut self.on_event).await;

            if input_tokens > 0 {
                self.last_input_tokens = input_tokens;
            }

            match stream_error {
                Some(err_msg) if attempts < MAX_ATTEMPTS && is_retryable(&err_msg) => {
                    attempts += 1;
                    self.wait_after_stream_error(attempts, &err_msg).await;
                }
                Some(err_msg) => return Err(AppError::Provider(err_msg)),
                None => return Ok((blocks, stop_reason)),
            }
        }
    }

    async fn wait_after_provider_error(&mut self, attempt: u32, message: &str) {
        let delay = retry_delay(attempt, message);
        tracing::warn!(?delay, attempt, "provider overloaded, retrying");
        (self.on_event)(build_retry_notice(attempt, delay, message));
        tokio::time::sleep(delay).await;
    }

    async fn wait_after_stream_error(&mut self, attempt: u32, message: &str) {
        let delay = retry_delay(attempt, message);
        tracing::warn!(?delay, attempt, "stream error, retrying");
        (self.on_event)(build_retry_notice(attempt, delay, message));
        tokio::time::sleep(delay).await;
    }
}

fn build_retry_notice(attempt: u32, delay: Duration, message: &str) -> EngineEvent {
    EngineEvent::RetryNotice {
        attempt,
        max_attempts: MAX_ATTEMPTS,
        delay_ms: delay.as_millis() as u64,
        message: truncate_error(message),
    }
}
