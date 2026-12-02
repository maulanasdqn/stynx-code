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
                provider: r.provider_label.clone(),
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

fn resolve_one(intern: &stynx_core::config::InternConfig) -> Option<ResolvedIntern> {
    let name = intern.name.trim();
    if name.is_empty() {
        return None;
    }
    let (spec, endpoint) = match crate::provider::resolve_intern_endpoint(intern) {
        Ok(resolved) => resolved,
        Err(err) => {
            tracing::warn!(name = %name, "Skipped an intern: {err}");
            return None;
        }
    };
    let description = intern.description.clone().unwrap_or_else(|| build_tool_description(name, &endpoint.model));
    Some(ResolvedIntern {
        name: name.to_string(),
        provider_label: spec.id.to_string(),
        description,
        base_url: endpoint.base_url,
        api_key: endpoint.api_key.unwrap_or_default(),
        model: endpoint.model,
    })
}
