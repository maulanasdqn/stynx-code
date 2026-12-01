use stynx_code_config::{InternConfig, Settings};

use super::provider_defaults;

pub struct InternInfo {
    pub name: String,
    pub provider: String,
    pub model: String,
    pub description: String,
    pub key_env: String,
    pub available: bool,
}

pub fn list_interns_current() -> Vec<InternInfo> {
    list_interns(&stynx_code_config::load_config())
}

pub fn list_interns(config: &Settings) -> Vec<InternInfo> {
    let mut out: Vec<InternInfo> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    for cfg in &config.interns {
        if seen.insert(cfg.name.to_lowercase()) {
            out.push(intern_info(
                cfg,
                cfg.description
                    .clone()
                    .unwrap_or_else(|| default_intern_description(&cfg.provider)),
            ));
        }
    }

    for cfg in legacy_env_interns() {
        if seen.insert(cfg.name.to_lowercase()) {
            let description = default_intern_description(&cfg.provider);
            out.push(intern_info(&cfg, description));
        }
    }

    out
}

fn intern_info(cfg: &InternConfig, description: String) -> InternInfo {
    InternInfo {
        name: cfg.name.clone(),
        provider: cfg.provider.clone(),
        model: cfg.model.clone(),
        description,
        key_env: intern_key_env(cfg),
        available: intern_api_key(cfg).is_some(),
    }
}

fn intern_key_env(cfg: &InternConfig) -> String {
    let (_, default_key_env, _) = provider_defaults(&cfg.provider);
    cfg.api_key_env
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_key_env.into())
}

fn default_intern_description(provider: &str) -> String {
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

fn intern_api_key(cfg: &InternConfig) -> Option<String> {
    let (_, default_key_env, _) = provider_defaults(&cfg.provider);
    let key_env = cfg
        .api_key_env
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_key_env.into());
    std::env::var(&key_env).ok().filter(|s| !s.trim().is_empty())
}

fn legacy_env_interns() -> Vec<InternConfig> {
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
