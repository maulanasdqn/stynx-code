use stynx_core::errors::{AppError, AppResult};

use crate::auth::domain::Credential;
use crate::auth::infrastructure::oauth::refresh::{
    apply_to_document, get_unix_time_ms, save_to_stynx_cache, RefreshedTokens,
};

use super::oauth_credential::{parse_oauth_state, resolve_oauth_state};

const KEYCHAIN_SERVICE: &str = "Claude Code-credentials";

pub fn resolve_keychain_oauth() -> AppResult<Credential> {
    let output = std::process::Command::new("security")
        .args(["find-generic-password", "-s", KEYCHAIN_SERVICE, "-w"])
        .output()
        .map_err(|e| AppError::Provider(format!("failed to run `security`: {e}")))?;

    if !output.status.success() {
        return Err(AppError::Provider(
            "no Claude Code credentials in Keychain".to_string(),
        ));
    }

    let json_text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let parsed: serde_json::Value = serde_json::from_str(&json_text)
        .map_err(|e| AppError::Provider(format!("failed to parse Keychain JSON: {e}")))?;

    let oauth = parsed
        .get("claudeAiOauth")
        .ok_or_else(|| AppError::Provider("no claudeAiOauth in Keychain data".to_string()))?;

    let state = parse_oauth_state(oauth)?;
    resolve_oauth_state(state, "Keychain", |fresh| save_to_keychain(&parsed, fresh))
}

fn save_to_keychain(document: &serde_json::Value, fresh: &RefreshedTokens) {
    let updated = apply_to_document(document, fresh);
    let serialized = match serde_json::to_string(&updated) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("failed to serialize refreshed Keychain credentials: {e}");
            save_to_stynx_cache(document, fresh);
            return;
        }
    };

    let account = load_keychain_account();

    let mut cmd = std::process::Command::new("security");
    cmd.args(["add-generic-password", "-U", "-s", KEYCHAIN_SERVICE]);
    if let Some(acct) = account.as_deref().filter(|a| !a.is_empty()) {
        cmd.args(["-a", acct]);
    }
    cmd.args(["-w", &serialized]);

    match cmd.output() {
        Ok(o) if o.status.success() => {
            tracing::info!(
                expires_in_s = (fresh.expires_at_ms.saturating_sub(get_unix_time_ms())) / 1000,
                "refreshed Claude Code OAuth token and updated Keychain"
            );
        }
        Ok(o) => {
            tracing::warn!(
                "failed to update Keychain ({}): {}",
                o.status,
                String::from_utf8_lossy(&o.stderr).trim()
            );
            save_to_stynx_cache(document, fresh);
        }
        Err(e) => {
            tracing::warn!("failed to run `security` to update Keychain: {e}");
            save_to_stynx_cache(document, fresh);
        }
    }
}

fn load_keychain_account() -> Option<String> {
    let output = std::process::Command::new("security")
        .args(["find-generic-password", "-s", KEYCHAIN_SERVICE])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("\"acct\"") {
            let value = rest.rsplit_once('=').map(|(_, v)| v.trim().trim_matches('"'));
            if let Some(value) = value
                && !value.is_empty()
                && value != "<NULL>"
            {
                return Some(value.to_string());
            }
        }
    }
    None
}
