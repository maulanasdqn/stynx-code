use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{json, Value};
use stynx_core::errors::{AppError, AppResult};

const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
const TOKEN_URL: &str = "https://console.anthropic.com/v1/oauth/token";

const REFRESH_MARGIN_MS: u64 = 5 * 60 * 1000;

pub fn get_unix_time_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct OAuthState {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at_ms: u64,
}

impl OAuthState {
    pub fn needs_refresh(&self) -> bool {
        self.expires_at_ms > 0
            && get_unix_time_ms().saturating_add(REFRESH_MARGIN_MS) >= self.expires_at_ms
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at_ms > 0 && get_unix_time_ms() >= self.expires_at_ms
    }
}

#[derive(Debug, Clone)]
pub struct RefreshedTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at_ms: u64,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
}

pub fn refresh_access_token(refresh_token: &str) -> AppResult<RefreshedTokens> {
    let refresh_owned = refresh_token.to_string();
    std::thread::spawn(move || refresh_blocking(&refresh_owned))
        .join()
        .map_err(|_| AppError::Provider("token refresh thread panicked".to_string()))?
}

fn refresh_blocking(refresh_token: &str) -> AppResult<RefreshedTokens> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| AppError::Provider(format!("failed to build refresh HTTP client: {e}")))?;

    let payload = json!({
        "grant_type": "refresh_token",
        "refresh_token": refresh_token,
        "client_id": CLIENT_ID,
    });

    let response = client
        .post(TOKEN_URL)
        .header("Content-Type", "application/json")
        .header("User-Agent", "claude-cli/2.1.87 (external, cli)")
        .json(&payload)
        .send()
        .map_err(|e| AppError::Provider(format!("token refresh request failed: {e}")))?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().unwrap_or_default();
        return Err(AppError::Provider(format!(
            "token refresh rejected ({status}): {body}"
        )));
    }

    let parsed: TokenResponse = response
        .json()
        .map_err(|e| AppError::Provider(format!("failed to parse refresh response: {e}")))?;

    let expires_in = parsed.expires_in.unwrap_or(3600);
    let expires_at_ms = get_unix_time_ms().saturating_add(expires_in.saturating_mul(1000));

    Ok(RefreshedTokens {
        access_token: parsed.access_token,
        refresh_token: parsed
            .refresh_token
            .unwrap_or_else(|| refresh_token.to_string()),
        expires_at_ms,
    })
}

pub fn apply_to_document(document: &Value, fresh: &RefreshedTokens) -> Value {
    let mut updated = document.clone();
    let oauth = updated
        .as_object_mut()
        .and_then(|o| o.entry("claudeAiOauth").or_insert_with(|| json!({})).as_object_mut());
    if let Some(oauth) = oauth {
        oauth.insert("accessToken".into(), json!(fresh.access_token));
        oauth.insert("refreshToken".into(), json!(fresh.refresh_token));
        oauth.insert("expiresAt".into(), json!(fresh.expires_at_ms));
    }
    updated
}

pub fn write_credentials_file(path: &Path, document: &Value) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::Provider(format!("failed to create {}: {e}", parent.display()))
        })?;
    }
    let json = serde_json::to_string_pretty(document)
        .map_err(|e| AppError::Provider(format!("failed to serialize credentials: {e}")))?;
    std::fs::write(path, json)
        .map_err(|e| AppError::Provider(format!("failed to write {}: {e}", path.display())))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn resolve_stynx_credentials_path() -> Option<PathBuf> {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok()?;
    Some(PathBuf::from(home).join(".stynx").join(".credentials.json"))
}

pub fn save_to_stynx_cache(document: &Value, fresh: &RefreshedTokens) {
    let Some(path) = resolve_stynx_credentials_path() else {
        return;
    };
    let updated = apply_to_document(document, fresh);
    if let Err(e) = write_credentials_file(&path, &updated) {
        tracing::warn!("failed to cache refreshed OAuth token to {}: {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_state(expires_at_ms: u64) -> OAuthState {
        OAuthState {
            access_token: "at".to_string(),
            refresh_token: Some("rt".to_string()),
            expires_at_ms,
        }
    }

    #[test]
    fn test_unknown_expiry_never_refreshes() {
        let s = build_state(0);
        assert!(!s.needs_refresh());
        assert!(!s.is_expired());
    }

    #[test]
    fn test_far_future_token_is_fresh() {
        let s = build_state(get_unix_time_ms() + 60 * 60 * 1000);
        assert!(!s.needs_refresh());
        assert!(!s.is_expired());
    }

    #[test]
    fn test_token_within_margin_refreshes_but_is_not_expired() {
        let s = build_state(get_unix_time_ms() + 60 * 1000);
        assert!(s.needs_refresh());
        assert!(!s.is_expired());
    }

    #[test]
    fn test_past_token_is_expired_and_refreshes() {
        let s = build_state(get_unix_time_ms().saturating_sub(1000));
        assert!(s.needs_refresh());
        assert!(s.is_expired());
    }

    #[test]
    fn test_apply_updates_tokens_and_preserves_other_fields() {
        let doc = json!({
            "claudeAiOauth": {
                "accessToken": "old-at",
                "refreshToken": "old-rt",
                "expiresAt": 1u64,
                "scopes": ["user:inference"],
            }
        });
        let fresh = RefreshedTokens {
            access_token: "new-at".to_string(),
            refresh_token: "new-rt".to_string(),
            expires_at_ms: 999,
        };
        let out = apply_to_document(&doc, &fresh);
        let oauth = &out["claudeAiOauth"];
        assert_eq!(oauth["accessToken"], json!("new-at"));
        assert_eq!(oauth["refreshToken"], json!("new-rt"));
        assert_eq!(oauth["expiresAt"], json!(999));
        assert_eq!(oauth["scopes"], json!(["user:inference"]));
    }
}
