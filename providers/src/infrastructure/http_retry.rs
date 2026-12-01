use reqwest::{RequestBuilder, Response};
use stynx_core::errors::{AppError, AppResult};

const BASE_BACKOFF_MS: u64 = 300;

pub(crate) async fn send_with_retry(builder: RequestBuilder, label: &str) -> AppResult<Response> {
    const MAX_ATTEMPTS: u32 = 4;

    for attempt in 1..=MAX_ATTEMPTS {
        let request = match builder.try_clone() {
            Some(r) => r,
            None => {
                return builder
                    .send()
                    .await
                    .map_err(|e| AppError::Provider(format!("{label} request failed: {e}")));
            }
        };

        match request.send().await {
            Ok(resp) => return Ok(resp),
            Err(e) => {
                let transient = e.is_connect() || e.is_timeout() || e.is_request();
                if attempt == MAX_ATTEMPTS || !transient {
                    return Err(AppError::Provider(format!(
                        "{label} request failed after {attempt} attempt(s): {e}"
                    )));
                }
                let backoff_ms = BASE_BACKOFF_MS << (attempt - 1);
                tracing::warn!(
                    label = %label,
                    attempt,
                    error = %e,
                    "transient request failure; retrying in {backoff_ms}ms",
                );
                tokio::time::sleep(std::time::Duration::from_millis(backoff_ms)).await;
            }
        }
    }

    Err(AppError::Provider(format!("{label} request failed")))
}
