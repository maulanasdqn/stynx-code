use std::path::PathBuf;

use crate::application::interns::{InternEntry, find_settings_path};

pub(super) struct Provider {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    key_env: &'static str,
}

pub(super) const PROVIDERS: &[Provider] = &[
    Provider { id: "deepseek", label: "DeepSeek", key_env: "DEEPSEEK_API_KEY" },
    Provider { id: "openrouter", label: "OpenRouter", key_env: "OPENROUTER_API_KEY" },
    Provider { id: "openai", label: "OpenAI", key_env: "OPENAI_API_KEY" },
    Provider { id: "qwen", label: "Qwen", key_env: "QWEN_API_KEY" },
    Provider { id: "custom", label: "Custom (OpenAI-compatible)", key_env: "" },
];

pub(super) const CUSTOM: &str = "custom";

fn get_preset_key_env(provider: &str) -> &'static str {
    PROVIDERS.iter().find(|preset| preset.id == provider).map_or("", |preset| preset.key_env)
}

fn normalize_optional(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

pub(super) fn resolve_key_env(entry: &InternEntry) -> Option<String> {
    normalize_optional(entry.api_key_env.as_deref())
        .or_else(|| normalize_optional(Some(get_preset_key_env(&entry.provider))))
        .map(str::to_string)
}

pub(super) fn is_valid(entry: &InternEntry) -> bool {
    !entry.name.trim().is_empty()
        && !entry.model.trim().is_empty()
        && (entry.provider != CUSTOM
            || (normalize_optional(entry.base_url.as_deref()).is_some() && normalize_optional(entry.api_key_env.as_deref()).is_some()))
}

pub fn resolve_settings_path() -> Result<PathBuf, String> {
    find_settings_path().ok_or_else(|| "cannot determine home directory".into())
}

pub(super) fn get_key_env_placeholder(provider: &str) -> &'static str {
    match get_preset_key_env(provider) {
        "" => "MY_PROVIDER_API_KEY",
        key => key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_intern_entry(provider: &str) -> InternEntry {
        InternEntry { name: "netra".into(), provider: provider.into(), model: "m".into(), ..Default::default() }
    }

    #[test]
    fn test_key_env_prefers_the_override() {
        assert_eq!(resolve_key_env(&build_intern_entry("deepseek")).as_deref(), Some("DEEPSEEK_API_KEY"));
        let custom = InternEntry { api_key_env: Some(" MY_KEY ".into()), ..build_intern_entry("deepseek") };
        assert_eq!(resolve_key_env(&custom).as_deref(), Some("MY_KEY"));
        assert_eq!(resolve_key_env(&build_intern_entry("custom")), None);
        assert_eq!(resolve_key_env(&build_intern_entry("unknown")), None);
    }

    #[test]
    fn test_validation_requires_name_model_and_custom_endpoint() {
        assert!(is_valid(&build_intern_entry("openai")));
        assert!(!is_valid(&InternEntry { name: "  ".into(), ..build_intern_entry("openai") }));
        assert!(!is_valid(&InternEntry { model: String::new(), ..build_intern_entry("openai") }));
        assert!(!is_valid(&build_intern_entry("custom")));
        assert!(!is_valid(&InternEntry { base_url: Some("https://x/v1".into()), ..build_intern_entry("custom") }));
        assert!(is_valid(&InternEntry {
            base_url: Some("https://x/v1".into()),
            api_key_env: Some("X_KEY".into()),
            ..build_intern_entry("custom")
        }));
    }
}
