use std::sync::Arc;

use stynx_core::Provider;
use stynx_core::config::{InternConfig, ProviderSettings};
use stynx_providers::catalog::{CUSTOM_ID, KeyPolicy, ProviderSpec, find_provider_spec};
use stynx_providers::OpenAiProvider;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderEndpoint {
    pub base_url: String,
    pub key_env: String,
    pub api_key: Option<String>,
    pub model: String,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EndpointError {
    #[error("provider \"{provider}\" is not known. Use an id from the provider list, or \"custom\"")]
    UnknownProvider { provider: String },
    #[error("\"{name}\" uses the native Anthropic API. Select \"claude\" as the main provider instead")]
    NativeProtocol { name: String },
    #[error("\"{name}\" has no base URL. Set base_url for it in ~/.stynx/settings.json")]
    MissingBaseUrl { name: String },
    #[error("\"{name}\" has no API key. Set {key_env}, or add the key in the Providers window of the desktop app")]
    MissingKey { name: String, key_env: String },
}

pub fn read_env(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    std::env::var(name).ok().map(|value| value.trim().to_string()).filter(|value| !value.is_empty())
}

fn pick_text(values: [Option<String>; 3]) -> String {
    values
        .into_iter()
        .flatten()
        .map(|value| value.trim().to_string())
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}

pub fn resolve_endpoint(spec: &ProviderSpec, settings: Option<&ProviderSettings>) -> ProviderEndpoint {
    let saved = settings.cloned().unwrap_or_default();
    let base_url = pick_text([saved.base_url, read_env(&spec.base_url_env()), Some(spec.base_url.to_string())]);
    let key_env = pick_text([saved.api_key_env, Some(spec.key_env.to_string()), None]);
    let model = pick_text([saved.model, read_env(&spec.model_env()), Some(spec.default_model().to_string())]);
    let api_key = read_env(&key_env);
    ProviderEndpoint { base_url, key_env, api_key, model }
}

pub fn is_connected(spec: &ProviderSpec, endpoint: &ProviderEndpoint, settings: Option<&ProviderSettings>) -> bool {
    if spec.is_native() || endpoint.base_url.is_empty() {
        return false;
    }
    match spec.key_policy {
        KeyPolicy::Required => endpoint.api_key.is_some(),
        KeyPolicy::Optional | KeyPolicy::Unused => settings.is_some_and(|saved| saved.is_enabled),
    }
}

pub fn validate_endpoint(spec: &ProviderSpec, endpoint: &ProviderEndpoint, name: &str) -> Result<(), EndpointError> {
    if spec.is_native() {
        return Err(EndpointError::NativeProtocol { name: name.to_string() });
    }
    if endpoint.base_url.is_empty() {
        return Err(EndpointError::MissingBaseUrl { name: name.to_string() });
    }
    if spec.key_policy == KeyPolicy::Required && endpoint.api_key.is_none() {
        return Err(EndpointError::MissingKey { name: name.to_string(), key_env: endpoint.key_env.clone() });
    }
    Ok(())
}

pub fn resolve_intern_endpoint(intern: &InternConfig) -> Result<(&'static ProviderSpec, ProviderEndpoint), EndpointError> {
    let provider = intern.provider.trim();
    let spec = find_provider_spec(provider)
        .ok_or_else(|| EndpointError::UnknownProvider { provider: provider.to_string() })?;
    let settings = ProviderSettings {
        base_url: intern.base_url.clone(),
        model: Some(intern.model.clone()),
        api_key_env: intern.api_key_env.clone(),
        is_enabled: true,
    };
    let mut endpoint = resolve_endpoint(spec, Some(&settings));
    if spec.id == CUSTOM_ID && intern.base_url.is_none() {
        endpoint.base_url.clear();
    }
    validate_endpoint(spec, &endpoint, intern.name.trim())?;
    Ok((spec, endpoint))
}

pub fn build_compatible_provider(spec: &ProviderSpec, endpoint: &ProviderEndpoint) -> Arc<dyn Provider> {
    let api_key = endpoint.api_key.clone().unwrap_or_default();
    let provider = OpenAiProvider::new(spec.id, endpoint.base_url.clone(), api_key, &endpoint.model);
    Arc::new(provider.with_dialect(spec.dialect))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_intern(provider: &str) -> InternConfig {
        InternConfig {
            name: "netra".into(),
            provider: provider.into(),
            model: "m".into(),
            description: None,
            base_url: None,
            api_key_env: Some("STYNX_TEST_UNSET_KEY".into()),
        }
    }

    #[test]
    fn test_saved_settings_win_over_the_catalog() {
        let spec = find_provider_spec("ollama").expect("the catalog has an ollama entry");
        let saved = ProviderSettings { model: Some("llama3.3".into()), ..Default::default() };
        let endpoint = resolve_endpoint(spec, Some(&saved));
        assert_eq!(endpoint.model, "llama3.3");
        assert_eq!(endpoint.base_url, spec.base_url);
        assert!(!is_connected(spec, &endpoint, Some(&saved)));
        let enabled = ProviderSettings { is_enabled: true, ..saved };
        assert!(is_connected(spec, &endpoint, Some(&enabled)));
    }

    #[test]
    fn test_intern_endpoint_reports_each_failure() {
        let unknown = resolve_intern_endpoint(&build_intern("nope")).map(|_| ());
        assert_eq!(unknown, Err(EndpointError::UnknownProvider { provider: "nope".into() }));
        let custom = resolve_intern_endpoint(&build_intern("custom")).map(|_| ());
        assert_eq!(custom, Err(EndpointError::MissingBaseUrl { name: "netra".into() }));
        let keyless = resolve_intern_endpoint(&build_intern("groq")).map(|_| ());
        let missing = EndpointError::MissingKey { name: "netra".into(), key_env: "STYNX_TEST_UNSET_KEY".into() };
        assert_eq!(keyless, Err(missing));
        let local = InternConfig { base_url: Some("http://localhost:8000/v1".into()), ..build_intern("custom") };
        let (spec, endpoint) = resolve_intern_endpoint(&local).expect("a custom intern with a base URL resolves");
        assert_eq!((spec.id, endpoint.base_url.as_str()), ("custom", "http://localhost:8000/v1"));
    }
}
