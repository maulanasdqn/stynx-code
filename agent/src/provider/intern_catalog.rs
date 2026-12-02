use stynx_core::config::{InternConfig, Settings};

use stynx_providers::catalog::{KeyPolicy, find_provider_spec};

use super::endpoint::read_env;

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
        available: is_intern_available(cfg),
    }
}

fn resolve_key_env(intern: &InternConfig) -> String {
    let default_key_env = find_provider_spec(&intern.provider).map_or("", |spec| spec.key_env);
    intern
        .api_key_env
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default_key_env.into())
}

fn get_default_description(provider: &str) -> String {
    match provider.trim().to_lowercase().as_str() {
        "deepseek" => "Reasoning-heavy logic, tricky debugging, analysis",
        "qwen" => "General-purpose coding, refactors, drafting",
        "mimo" => "Mechanical / grunt work",
        "openrouter" => "Routed models via OpenRouter",
        "openai" => "OpenAI GPT models",
        other => find_provider_spec(other).map_or("OpenAI-compatible intern", |spec| spec.summary),
    }
    .to_string()
}

fn is_intern_available(intern: &InternConfig) -> bool {
    let needs_key = find_provider_spec(&intern.provider).is_none_or(|spec| spec.key_policy == KeyPolicy::Required);
    !needs_key || read_env(&resolve_key_env(intern)).is_some()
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
