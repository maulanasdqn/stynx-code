use stynx_agent::{KeySource, ProviderStatus};
use stynx_core::config::ProviderSettings;
use stynx_providers::catalog::{KeyPolicy, ProviderSpec};
use stynx_providers::{ModelQuery, fetch_model_ids};

pub struct ProviderDraft {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub is_enabled: bool,
}

pub struct ConnectionProbe {
    pub spec: &'static ProviderSpec,
    pub base_url: String,
    pub api_key: Option<String>,
}

pub fn load_statuses() -> Result<Vec<ProviderStatus>, String> {
    Ok(stynx_agent::list_provider_statuses())
}

pub fn save_draft(status: &ProviderStatus, draft: &ProviderDraft) -> Result<(), String> {
    let api_key = draft.api_key.trim();
    let key_env = status.endpoint.key_env.as_str();
    if !api_key.is_empty() && !key_env.is_empty() {
        stynx_agent::save_provider_key(key_env, api_key)?;
    }
    let settings = build_settings(status, draft);
    stynx_agent::save_provider_settings(status.spec.id, &settings).map_err(|err| err.to_string())
}

fn build_settings(status: &ProviderStatus, draft: &ProviderDraft) -> ProviderSettings {
    let spec = status.spec;
    let differs = |value: &str, default: &str| {
        let value = value.trim();
        (!value.is_empty() && value != default).then(|| value.to_string())
    };
    ProviderSettings {
        base_url: differs(&draft.base_url, spec.base_url),
        model: differs(&draft.model, spec.default_model()),
        api_key_env: status.settings.api_key_env.clone(),
        is_enabled: spec.key_policy != KeyPolicy::Required && draft.is_enabled,
    }
}

pub fn disconnect(status: &ProviderStatus) -> Result<(), String> {
    if status.key_source == KeySource::Saved {
        stynx_agent::remove_provider_key(&status.endpoint.key_env).map_err(|err| err.to_string())?;
    }
    if status.settings.is_enabled {
        let settings = ProviderSettings { is_enabled: false, ..status.settings.clone() };
        stynx_agent::save_provider_settings(status.spec.id, &settings).map_err(|err| err.to_string())?;
    }
    Ok(())
}

pub fn select_main_provider(id: &str) -> Result<(), String> {
    stynx_agent::save_main_provider(id).map_err(|err| err.to_string())
}

pub async fn fetch_models(probe: ConnectionProbe) -> Result<Vec<String>, String> {
    let query = ModelQuery { spec: probe.spec, base_url: &probe.base_url, api_key: probe.api_key.as_deref() };
    fetch_model_ids(&query).await.map_err(|err| err.to_string())
}

pub fn can_disconnect(status: &ProviderStatus) -> bool {
    status.key_source == KeySource::Saved || status.settings.is_enabled
}

#[cfg(test)]
mod tests {
    use stynx_agent::ProviderEndpoint;
    use stynx_providers::find_provider_spec;

    use super::*;

    fn build_status(id: &str) -> ProviderStatus {
        let spec = find_provider_spec(id).expect("the catalog has this provider");
        ProviderStatus {
            spec,
            endpoint: ProviderEndpoint {
                base_url: spec.base_url.into(),
                key_env: spec.key_env.into(),
                api_key: None,
                model: spec.default_model().into(),
            },
            settings: ProviderSettings::default(),
            key_source: KeySource::Missing,
            is_connected: false,
        }
    }

    #[test]
    fn test_settings_keep_only_changed_values() {
        let status = build_status("ollama");
        let draft = ProviderDraft {
            api_key: String::new(),
            base_url: " http://localhost:11434/v1 ".into(),
            model: "llama3.3".into(),
            is_enabled: true,
        };
        let settings = build_settings(&status, &draft);
        assert_eq!(settings.base_url, None);
        assert_eq!(settings.model.as_deref(), Some("llama3.3"));
        assert!(settings.is_enabled);
        let openai = build_settings(&build_status("openai"), &draft);
        assert!(!openai.is_enabled);
    }
}
