use stynx_code_auth::Credential;

use super::AnthropicProvider;

const OAUTH_REFRESH_MARGIN_MS: u64 = 5 * 60 * 1000;

fn get_unix_time_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl AnthropicProvider {
    pub(super) fn credential_snapshot(&self) -> Credential {
        self.credential
            .read()
            .expect("credential lock poisoned")
            .clone()
    }

    pub(super) async fn active_credential(&self) -> Credential {
        let current = self.credential_snapshot();
        let near_expiry = matches!(
            &current,
            Credential::ClaudeCodeOAuth { expires_at, .. }
                if *expires_at > 0 && get_unix_time_ms().saturating_add(OAUTH_REFRESH_MARGIN_MS) >= *expires_at
        );
        if !near_expiry {
            return current;
        }

        match tokio::task::spawn_blocking(stynx_code_auth::resolve_credential).await {
            Ok(Ok(fresh)) if fresh.is_oauth() => {
                if let Ok(mut guard) = self.credential.write() {
                    *guard = fresh.clone();
                }
                fresh
            }
            Ok(Ok(_)) => current,
            Ok(Err(e)) => {
                tracing::warn!("in-session OAuth token refresh failed: {e}");
                current
            }
            Err(e) => {
                tracing::warn!("in-session OAuth token refresh task failed: {e}");
                current
            }
        }
    }
}
