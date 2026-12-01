use super::environment::{
    resolve_legacy_deepseek, resolve_legacy_mimo, resolve_legacy_qwen, resolve_openrouter_interns,
    resolve_qwen_interns,
};
use super::{ResolvedIntern, build_tool_description};

pub fn resolve_main_intern_candidates(config: &stynx_core::config::Settings) -> Vec<stynx_core::config::InternConfig> {
    let mut out: Vec<stynx_core::config::InternConfig> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for cfg in &config.interns {
        if resolve_one(cfg).is_some() && seen.insert(cfg.name.clone()) {
            out.push(cfg.clone());
        }
    }
    for r in resolve_interns(config) {
        if seen.insert(r.name.clone()) {
            out.push(stynx_core::config::InternConfig {
                name: r.name.clone(),
                provider: if r.provider_label == "custom" { "custom".into() } else { r.provider_label.clone() },
                model: r.model.clone(),
                description: None,
                base_url: Some(r.base_url.clone()),
                api_key_env: None,
            });
        }
    }
    out
}

pub(super) fn resolve_interns(config: &stynx_core::config::Settings) -> Vec<ResolvedIntern> {
    let mut out: Vec<ResolvedIntern> = Vec::new();
    let mut names: std::collections::HashSet<String> = std::collections::HashSet::new();

    for cfg in &config.interns {
        if let Some(r) = resolve_one(cfg) {
            if names.insert(r.name.clone()) {
                out.push(r);
            }
        }
    }

    if !names.contains("deepseek") {
        if let Some(r) = resolve_legacy_deepseek() {
            names.insert(r.name.clone());
            out.push(r);
        }
    }

    if !names.contains("qwen") {
        if let Some(r) = resolve_legacy_qwen() {
            names.insert(r.name.clone());
            out.push(r);
        }
    }

    if !names.contains("mimo") {
        if let Some(r) = resolve_legacy_mimo() {
            names.insert(r.name.clone());
            out.push(r);
        }
    }

    for r in resolve_openrouter_interns() {
        if names.insert(r.name.clone()) {
            out.push(r);
        }
    }

    for r in resolve_qwen_interns() {
        if names.insert(r.name.clone()) {
            out.push(r);
        }
    }

    out
}

fn resolve_one(cfg: &stynx_core::config::InternConfig) -> Option<ResolvedIntern> {
    let name = cfg.name.trim();
    if name.is_empty() { return None; }
    let provider = cfg.provider.trim().to_lowercase();

    let (default_base, default_key_env, provider_label) = match provider.as_str() {
        "deepseek" => ("https://api.deepseek.com/v1", "DEEPSEEK_API_KEY", "deepseek"),
        "openrouter" => ("https://openrouter.ai/api/v1", "OPENROUTER_API_KEY", "openrouter"),
        "openai" => ("https://api.openai.com/v1", "OPENAI_API_KEY", "openai"),
        "qwen" => (
            "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
            "QWEN_API_KEY",
            "qwen",
        ),
        "custom" => ("", "", "custom"),
        _ => {
            tracing::warn!(name = %name, provider = %provider, "unknown intern provider, skipping");
            return None;
        }
    };

    let base_url = cfg.base_url.clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_base.to_string());
    if base_url.is_empty() {
        tracing::warn!(name = %name, "custom intern needs base_url, skipping");
        return None;
    }

    let key_env = cfg.api_key_env.clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_key_env.to_string());
    let api_key = std::env::var(&key_env).ok().filter(|s| !s.trim().is_empty());
    let api_key = match api_key {
        Some(k) => k,
        None => {
            tracing::warn!(name = %name, env = %key_env, "intern missing api key in env, skipping");
            return None;
        }
    };

    let description = cfg.description.clone().unwrap_or_else(|| build_tool_description(name, &cfg.model));

    Some(ResolvedIntern {
        name: name.to_string(),
        provider_label: provider_label.to_string(),
        description,
        base_url,
        api_key,
        model: cfg.model.clone(),
    })
}
