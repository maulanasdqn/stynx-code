use stynx_core::errors::{AppError, AppResult};

use crate::auth::domain::Credential;
use crate::auth::infrastructure::{resolve_file_oauth, resolve_keychain_oauth, resolve_settings_json};

pub fn resolve_credential() -> AppResult<Credential> {
    if let Ok(key) = std::env::var("ANTHROPIC_API_KEY") {
        tracing::info!("using Anthropic API key");
        return Ok(Credential::ApiKey {
            api_key: key,
            base_url: "https://api.anthropic.com".to_string(),
        });
    }

    if let Some(cred) = find_claude_code_credential() {
        return Ok(cred);
    }

    if let Ok(key) = std::env::var("OPENROUTER_API_KEY") {
        tracing::info!("using OpenRouter");
        return Ok(Credential::ApiKey {
            api_key: key,
            base_url: "https://openrouter.ai/api".to_string(),
        });
    }

    Err(AppError::Provider(
        "no credentials found. Set ANTHROPIC_API_KEY, ANTHROPIC_AUTH_TOKEN (from settings.json), OPENROUTER_API_KEY, or log in with `claude`"
            .to_string(),
    ))
}

fn find_claude_code_credential() -> Option<Credential> {
    match resolve_keychain_oauth() {
        Ok(cred) => {
            tracing::info!("using Claude Code OAuth from macOS Keychain");
            return Some(cred);
        }
        Err(e) => {
            tracing::debug!("keychain OAuth not available: {e}");
        }
    }

    match resolve_file_oauth() {
        Ok(cred) => {
            tracing::info!("using Claude Code OAuth from credentials file");
            return Some(cred);
        }
        Err(e) => {
            tracing::debug!("file OAuth not available: {e}");
        }
    }

    match resolve_settings_json() {
        Ok(cred) => {
            tracing::info!("using Claude Code auth from settings.json");
            return Some(cred);
        }
        Err(e) => {
            tracing::debug!("settings.json not available: {e}");
        }
    }

    None
}
