use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use stynx_providers::auth::Credential;
use stynx_core::config::{InternConfig, Settings};
use stynx_providers::{AnthropicProvider, OpenAiProvider};
use stynx_core::Provider;

mod intern_catalog;

pub use intern_catalog::{InternSummary, list_interns, list_interns_current};

pub struct ResolvedProvider {
    pub provider: Arc<dyn Provider>,
    pub anthropic: Option<Arc<AnthropicProvider>>,
    pub label: String,
}

enum Candidate {
    Claude,
    Intern(InternConfig),
}

fn list_candidates(config: &Settings, claude_available: bool) -> Vec<(String, Candidate)> {
    let mut out: Vec<(String, Candidate)> = Vec::new();
    if claude_available {
        out.push(("claude".to_string(), Candidate::Claude));
    }
    for cfg in crate::interns::resolve_main_intern_candidates(config) {
        out.push((cfg.name.clone(), Candidate::Intern(cfg)));
    }
    out
}

pub fn list_main_providers() -> Vec<String> {
    let config = stynx_core::config::load_config();
    let claude_available = stynx_providers::auth::resolve_credential().is_ok();
    list_candidates(&config, claude_available)
        .into_iter()
        .map(|(label, _)| label)
        .collect()
}

fn pick_index(
    override_label: Option<&str>,
    config: &Settings,
    list: &[(String, Candidate)],
) -> usize {
    let configured = override_label
        .map(str::to_string)
        .or_else(|| std::env::var("STYNX_MAIN_PROVIDER").ok())
        .or_else(|| config.main_provider.clone());
    if let Some(name) = configured.as_deref().map(str::trim).filter(|s| !s.is_empty())
        && let Some(i) = list.iter().position(|(label, _)| label.eq_ignore_ascii_case(name))
    {
        return i;
    }
    0
}

pub fn resolve_provider(
    config: &Settings,
    credential: Option<Credential>,
    mode_flag: Arc<AtomicU8>,
    override_label: Option<&str>,
) -> Result<ResolvedProvider, String> {
    let list = list_candidates(config, credential.is_some());
    if list.is_empty() {
        return Err(
            "No credentials found. Configure Claude (ANTHROPIC_API_KEY / OAuth login) or an \
             intern provider (e.g. DEEPSEEK_API_KEY, QWEN_API_KEY, OPENROUTER_API_KEY)."
                .to_string(),
        );
    }
    let index = pick_index(override_label, config, &list);
    let (label, candidate) = &list[index];

    match candidate {
        Candidate::Claude => {
            let cred = credential.ok_or("claude selected but credential missing")?;
            let provider = Arc::new(AnthropicProvider::new(cred, mode_flag));
            Ok(ResolvedProvider {
                provider: provider.clone(),
                anthropic: Some(provider),
                label: label.clone(),
            })
        }
        Candidate::Intern(cfg) => {
            let provider = build_openai_provider(cfg)?;
            Ok(ResolvedProvider { provider, anthropic: None, label: label.clone() })
        }
    }
}

fn get_provider_defaults(provider: &str) -> (&'static str, &'static str, &'static str) {
    match provider.trim().to_lowercase().as_str() {
        "deepseek" => ("https://api.deepseek.com/v1", "DEEPSEEK_API_KEY", "deepseek"),
        "openrouter" => ("https://openrouter.ai/api/v1", "OPENROUTER_API_KEY", "openrouter"),
        "openai" => ("https://api.openai.com/v1", "OPENAI_API_KEY", "openai"),
        "qwen" => (
            "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
            "QWEN_API_KEY",
            "qwen",
        ),
        "mimo" | "custom" => ("https://api.xiaomimimo.com/v1", "MIMO_API_KEY", "custom"),
        _ => ("", "", "custom"),
    }
}

fn build_openai_provider(cfg: &InternConfig) -> Result<Arc<dyn Provider>, String> {
    let (default_base, default_key_env, provider_label) = get_provider_defaults(&cfg.provider);
    let base_url = cfg
        .base_url
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_base.into());
    let key_env = cfg
        .api_key_env
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_key_env.into());
    let api_key = std::env::var(&key_env)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("provider '{}' selected but {} is not set", cfg.name, key_env))?;
    Ok(Arc::new(OpenAiProvider::new(
        provider_label,
        base_url,
        api_key,
        &cfg.model,
    )))
}
