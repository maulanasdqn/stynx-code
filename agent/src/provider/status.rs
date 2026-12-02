use std::collections::HashMap;

use stynx_core::config::{ProviderSettings, Settings};
use stynx_providers::auth::Credential;
use stynx_providers::catalog::{KeyPolicy, ProviderSpec, list_provider_specs};

use super::endpoint::{ProviderEndpoint, is_connected, resolve_endpoint};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    Saved,
    Environment,
    ClaudeLogin,
    OpenRouterKey,
    Missing,
    Unused,
}

#[derive(Debug, Clone)]
pub struct ProviderStatus {
    pub spec: &'static ProviderSpec,
    pub endpoint: ProviderEndpoint,
    pub settings: ProviderSettings,
    pub key_source: KeySource,
    pub is_connected: bool,
}

struct StatusContext<'a> {
    config: &'a Settings,
    saved_keys: &'a HashMap<String, String>,
    credential: Option<&'a Credential>,
}

pub fn list_provider_statuses() -> Vec<ProviderStatus> {
    let config = stynx_core::config::load_config();
    let saved_keys = crate::keys::load_key_file();
    let credential = stynx_providers::auth::resolve_credential().ok();
    let context = StatusContext { config: &config, saved_keys: &saved_keys, credential: credential.as_ref() };
    list_provider_specs().map(|spec| build_status(spec, &context)).collect()
}

fn build_status(spec: &'static ProviderSpec, context: &StatusContext<'_>) -> ProviderStatus {
    let settings = context.config.providers.get(spec.id).cloned().unwrap_or_default();
    let endpoint = resolve_endpoint(spec, Some(&settings));
    let key_source = find_key_source(spec, &endpoint, context);
    let is_connected = if spec.is_native() {
        context.credential.is_some()
    } else {
        is_connected(spec, &endpoint, Some(&settings))
    };
    ProviderStatus { spec, endpoint, settings, key_source, is_connected }
}

fn find_key_source(spec: &ProviderSpec, endpoint: &ProviderEndpoint, context: &StatusContext<'_>) -> KeySource {
    if spec.key_policy == KeyPolicy::Unused {
        return KeySource::Unused;
    }
    if let Some(value) = &endpoint.api_key {
        let is_saved = context.saved_keys.get(&endpoint.key_env) == Some(value);
        return if is_saved { KeySource::Saved } else { KeySource::Environment };
    }
    if !spec.is_native() {
        return KeySource::Missing;
    }
    match context.credential {
        Some(credential) if credential.is_oauth() => KeySource::ClaudeLogin,
        Some(_) => KeySource::OpenRouterKey,
        None => KeySource::Missing,
    }
}
