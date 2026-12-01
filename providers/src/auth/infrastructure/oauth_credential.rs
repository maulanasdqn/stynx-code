use serde_json::Value;
use stynx_core::errors::{AppError, AppResult};

use crate::auth::domain::Credential;
use crate::auth::infrastructure::oauth::refresh::{refresh_access_token, OAuthState, RefreshedTokens};

pub(super) fn parse_oauth_state(oauth: &Value) -> AppResult<OAuthState> {
    let access_token = oauth
        .get("accessToken")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Provider("no accessToken in OAuth data".to_string()))?
        .to_string();

    let refresh_token = oauth
        .get("refreshToken")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let expires_at = oauth.get("expiresAt").and_then(|v| v.as_u64()).unwrap_or(0);

    Ok(OAuthState {
        access_token,
        refresh_token,
        expires_at_ms: expires_at,
    })
}

pub(super) fn resolve_oauth_state(
    state: OAuthState,
    source: &str,
    save: impl FnOnce(&RefreshedTokens),
) -> AppResult<Credential> {
    if state.needs_refresh()
        && let Some(fresh) = refresh_expiring_tokens(&state, source, save)?
    {
        return Ok(Credential::ClaudeCodeOAuth {
            access_token: fresh.access_token,
            expires_at: fresh.expires_at_ms,
        });
    }

    Ok(Credential::ClaudeCodeOAuth {
        access_token: state.access_token,
        expires_at: state.expires_at_ms,
    })
}

fn refresh_expiring_tokens(
    state: &OAuthState,
    source: &str,
    save: impl FnOnce(&RefreshedTokens),
) -> AppResult<Option<RefreshedTokens>> {
    let Some(rt) = state.refresh_token.as_deref() else {
        if state.is_expired() {
            return Err(AppError::Provider(
                "Claude Code OAuth token expired. Run `claude` to refresh your session."
                    .to_string(),
            ));
        }
        return Ok(None);
    };
    match refresh_access_token(rt) {
        Ok(fresh) => {
            save(&fresh);
            Ok(Some(fresh))
        }
        Err(e) => {
            tracing::warn!("{source} OAuth token refresh failed: {e}");
            if state.is_expired() {
                return Err(AppError::Provider(
                    "Claude Code OAuth token expired and refresh failed. Run `claude` to refresh your session."
                        .to_string(),
                ));
            }
            Ok(None)
        }
    }
}
