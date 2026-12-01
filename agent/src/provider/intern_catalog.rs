use stynx_core::config::{InternConfig, Settings};

use super::get_provider_defaults;

pub struct InternSummary {
    pub name: String,
    pub provider: String,
    pub model: String,
    pub description: String,
    pub key_env: String,
    pub available: bool,
}

pub fn list_interns_current() -> Vec<InternSummary> {
    list_interns(&stynx_core::config::load_config())
}

pub fn list_interns(config: &Settings) -> Vec<InternSummary> {
    let mut out: Vec<InternSummary> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    for cfg in &config.interns {
        if seen.insert(cfg.name.to_lowercase()) {
            out.push(build_intern_summary(
                cfg,
                cfg.description
                    .clone()
                    .unwrap_or_else(|| get_default_description(&cfg.provider)),
            ));
        }
    }

    for cfg in list_legacy_interns() {
        if seen.insert(cfg.name.to_lowercase()) {
            let description = get_default_description(&cfg.provider);
            out.push(build_intern_summary(&cfg, description));
        }
    }

    out
}

fn build_intern_summary(cfg: &InternConfig, description: String) -> InternSummary {
    InternSummary {
        name: cfg.name.clone(),
        provider: cfg.provider.clone(),
        model: cfg.model.clone(),
        description,
        key_env: resolve_key_env(cfg),
        available: find_api_key(cfg).is_some(),
    }
}

fn resolve_key_env(cfg: &InternConfig) -> String {
    let (_, default_key_env, _) = get_provider_defaults(&cfg.provider);
    cfg.api_key_env
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_key_env.into())
}

fn get_default_description(provider: &str) -> String {
    match provider.trim().to_lowercase().as_str() {
        "deepseek" => "Reasoning-heavy logic, tricky debugging, analysis",
        "qwen" => "General-purpose coding, refactors, drafting",
        "mimo" => "Mechanical / grunt work",
        "openrouter" => "Routed models via OpenRouter",
        "openai" => "OpenAI GPT models",
        _ => "OpenAI-compatible intern",
    }
    .to_string()
}

fn find_api_key(cfg: &InternConfig) -> Option<String> {
    let (_, default_key_env, _) = get_provider_defaults(&cfg.provider);
    let key_env = cfg
        .api_key_env
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_key_env.into());
    std::env::var(&key_env).ok().filter(|s| !s.trim().is_empty())
}

fn list_legacy_interns() -> Vec<InternConfig> {
    [
        ("deepseek", "deepseek-v4-pro"),
        ("qwen", "qwen-plus"),
        ("mimo", "mimo-v2.5-pro"),
        ("openrouter", "openrouter/auto"),
        ("openai", "gpt-4o-mini"),
    ]
    .into_iter()
    .map(|(provider, model)| InternConfig {
        name: provider.to_string(),
        provider: provider.to_string(),
        model: model.to_string(),
        description: None,
        base_url: None,
        api_key_env: None,
    })
    .collect()
}
