use std::path::PathBuf;

use crate::application::interns::{InternEntry, settings_path};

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

fn preset_key_env(provider: &str) -> &'static str {
    PROVIDERS.iter().find(|preset| preset.id == provider).map_or("", |preset| preset.key_env)
}

fn filled(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

pub(super) fn key_env(entry: &InternEntry) -> Option<String> {
    filled(entry.api_key_env.as_deref())
        .or_else(|| filled(Some(preset_key_env(&entry.provider))))
        .map(str::to_string)
}

pub(super) fn is_valid(entry: &InternEntry) -> bool {
    !entry.name.trim().is_empty()
        && !entry.model.trim().is_empty()
        && (entry.provider != CUSTOM
            || (filled(entry.base_url.as_deref()).is_some() && filled(entry.api_key_env.as_deref()).is_some()))
}

pub fn settings_file() -> Result<PathBuf, String> {
    settings_path().ok_or_else(|| "cannot determine home directory".into())
}

pub(super) fn key_env_placeholder(provider: &str) -> &'static str {
    match preset_key_env(provider) {
        "" => "MY_PROVIDER_API_KEY",
        key => key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(provider: &str) -> InternEntry {
        InternEntry { name: "netra".into(), provider: provider.into(), model: "m".into(), ..Default::default() }
    }

    #[test]
    fn test_key_env_prefers_the_override() {
        assert_eq!(key_env(&entry("deepseek")).as_deref(), Some("DEEPSEEK_API_KEY"));
        let custom = InternEntry { api_key_env: Some(" MY_KEY ".into()), ..entry("deepseek") };
        assert_eq!(key_env(&custom).as_deref(), Some("MY_KEY"));
        assert_eq!(key_env(&entry("custom")), None);
        assert_eq!(key_env(&entry("unknown")), None);
    }

    #[test]
    fn test_validation_requires_name_model_and_custom_endpoint() {
        assert!(is_valid(&entry("openai")));
        assert!(!is_valid(&InternEntry { name: "  ".into(), ..entry("openai") }));
        assert!(!is_valid(&InternEntry { model: String::new(), ..entry("openai") }));
        assert!(!is_valid(&entry("custom")));
        assert!(!is_valid(&InternEntry { base_url: Some("https://x/v1".into()), ..entry("custom") }));
        assert!(is_valid(&InternEntry {
            base_url: Some("https://x/v1".into()),
            api_key_env: Some("X_KEY".into()),
            ..entry("custom")
        }));
    }
}
