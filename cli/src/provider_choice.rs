use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use stynx_providers::auth::Credential;
use stynx_core::config::{InternConfig, Settings};
use stynx_providers::{AnthropicProvider, OpenAiProvider};

use crate::infrastructure::cli::Cli;
use crate::infrastructure::event_renderer::render_error_box;
use crate::infrastructure::main_provider_picker::{MainProviderChoice, MainProviderKind};

pub(crate) struct MainProvider {
    pub(crate) provider: Arc<dyn stynx_core::Provider>,
    pub(crate) anthropic: Option<Arc<AnthropicProvider>>,
    label: String,
}

pub(crate) fn load_main_provider(cli: &Cli, config: &Settings, mode_flag: &Arc<AtomicU8>) -> MainProvider {
    let credential = stynx_providers::auth::resolve_credential().ok();
    let picked = resolve_main_provider(cli, config, credential.is_some());
    let main_provider = build_main_provider(picked, &credential, mode_flag);
    main_provider.apply_model_settings(cli, config);
    main_provider.apply_effort(cli, config);
    main_provider
}

pub(crate) fn resolve_main_provider(cli: &Cli, config: &Settings, has_credential: bool) -> MainProviderChoice {
    let mut candidates = crate::infrastructure::main_provider_picker::list_candidates(config, has_credential);
    if candidates.is_empty() {
        render_error_box(
            "No credentials found. Configure Claude (ANTHROPIC_API_KEY / OAuth login) or an intern provider (e.g. MIMO_API_KEY, DEEPSEEK_API_KEY, QWEN_API_KEY, OPENROUTER_API_KEY).",
        );
        std::process::exit(1);
    }
    let resolved_index = crate::infrastructure::main_provider_picker::resolve_choice(
        cli.provider.as_deref(),
        config,
        &candidates,
    );
    let picked_index = match resolved_index {
        Some(i) => i,
        None => read_provider_choice(&candidates),
    };
    candidates.swap_remove(picked_index)
}

fn read_provider_choice(candidates: &[MainProviderChoice]) -> usize {
    let index = crate::infrastructure::main_provider_picker::ask_choice(candidates).unwrap_or(0);
    let label = &candidates[index].label;
    if let Err(e) = crate::infrastructure::main_provider_picker::save_choice(label) {
        tracing::warn!("could not persist main_provider choice: {e}");
    }
    index
}

pub(crate) fn build_main_provider(
    picked: MainProviderChoice,
    credential: &Option<Credential>,
    mode_flag: &Arc<AtomicU8>,
) -> MainProvider {
    let mut anthropic_handle: Option<Arc<AnthropicProvider>> = None;
    let provider: Arc<dyn stynx_core::Provider> = match &picked.kind {
        MainProviderKind::Claude => {
            let cred = credential.clone().expect("claude picked but credential missing");
            let a = Arc::new(AnthropicProvider::new(cred, mode_flag.clone()));
            anthropic_handle = Some(a.clone());
            a
        }
        MainProviderKind::Intern(cfg) => build_intern_provider(cfg, &picked.label),
    };
    MainProvider { provider, anthropic: anthropic_handle, label: picked.label }
}

fn build_intern_provider(intern_config: &InternConfig, label: &str) -> Arc<dyn stynx_core::Provider> {
    let (default_base, default_key_env, provider_label) = match intern_config.provider.trim().to_lowercase().as_str() {
        "deepseek" => ("https://api.deepseek.com/v1", "DEEPSEEK_API_KEY", "deepseek"),
        "openrouter" => ("https://openrouter.ai/api/v1", "OPENROUTER_API_KEY", "openrouter"),
        "openai" => ("https://api.openai.com/v1", "OPENAI_API_KEY", "openai"),
        "qwen" => ("https://dashscope-intl.aliyuncs.com/compatible-mode/v1", "QWEN_API_KEY", "qwen"),
        "mimo" | "custom" => ("https://api.xiaomimimo.com/v1", "MIMO_API_KEY", "custom"),
        _ => ("", "", "custom"),
    };
    let base_url = intern_config.base_url.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| default_base.into());
    let key_env = intern_config.api_key_env.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| default_key_env.into());
    let api_key = match std::env::var(&key_env).ok().filter(|s| !s.trim().is_empty()) {
        Some(k) => k,
        None => {
            render_error_box(&format!("Main provider '{}' selected but {} is not set in env.", label, key_env));
            std::process::exit(1);
        }
    };
    Arc::new(OpenAiProvider::new(provider_label, base_url, api_key, &intern_config.model))
}

impl MainProvider {
    pub(crate) fn apply_model_settings(&self, cli: &Cli, config: &Settings) {
        let provider = &self.provider;
        if let Some(ref model) = cli.model { provider.set_model(model); }
        else if let Some(ref model) = config.model
            && stynx_agent::configured_model_applies(config, &self.label, model)
        {
            provider.set_model(model);
        }
        if let Ok(model) = std::env::var("MODEL") { provider.set_model(&model); }
        if let Some(mt) = config.max_tokens { provider.set_max_tokens(mt); }
        if let Some(total) = cli.thinking_budget {
            provider.set_max_tokens(total);
            let budget = total.saturating_sub(16384);
            provider.set_thinking_budget(budget);
        }
    }

    pub(crate) fn apply_effort(&self, cli: &Cli, config: &Settings) {
        let provider = &self.provider;
        let effort_value = std::env::var("CLAUDE_CODE_EFFORT_LEVEL").ok()
            .or_else(|| cli.effort.clone())
            .or_else(|| config.effort.clone());
        if let Some(ref effort) = effort_value {
            let level = effort.to_lowercase();
            if ["low", "medium", "high", "max"].contains(&level.as_str()) {
                provider.set_effort(&level);
                if level == "max" && cli.thinking_budget.is_none() {
                    provider.set_max_tokens(64000);
                }
            }
        }
    }
}
