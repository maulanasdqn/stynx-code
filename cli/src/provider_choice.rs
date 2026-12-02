use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use stynx_core::config::Settings;
use stynx_providers::AnthropicProvider;

use crate::infrastructure::cli::Cli;
use crate::infrastructure::event_renderer::render_error_box;
use crate::infrastructure::main_provider_picker::{ask_choice, resolve_choice};

const MISSING_PROVIDER_MESSAGE: &str = "No provider is connected. Log in with `claude`, set ANTHROPIC_API_KEY, or set the API key of another provider, such as OPENAI_API_KEY, GEMINI_API_KEY, DEEPSEEK_API_KEY, or OPENROUTER_API_KEY.";

pub(crate) struct MainProvider {
    pub(crate) provider: Arc<dyn stynx_core::Provider>,
    pub(crate) anthropic: Option<Arc<AnthropicProvider>>,
    label: String,
}

pub(crate) fn load_main_provider(cli: &Cli, config: &Settings, mode_flag: &Arc<AtomicU8>) -> MainProvider {
    let credential = stynx_providers::auth::resolve_credential().ok();
    let label = resolve_main_label(cli, config, credential.is_some());
    let resolved = match stynx_agent::resolve_provider(config, credential, mode_flag.clone(), Some(&label)) {
        Ok(resolved) => resolved,
        Err(message) => {
            render_error_box(&message);
            std::process::exit(1);
        }
    };
    let main_provider = MainProvider { provider: resolved.provider, anthropic: resolved.anthropic, label: resolved.label };
    main_provider.apply_model_settings(cli, config);
    main_provider.apply_effort(cli, config);
    main_provider
}

fn resolve_main_label(cli: &Cli, config: &Settings, has_credential: bool) -> String {
    let labels = stynx_agent::list_main_providers_for(config, has_credential);
    if labels.is_empty() {
        render_error_box(MISSING_PROVIDER_MESSAGE);
        std::process::exit(1);
    }
    let index = match resolve_choice(cli.provider.as_deref(), config, &labels) {
        Some(index) => index,
        None => read_provider_choice(&labels),
    };
    labels[index].clone()
}

fn read_provider_choice(labels: &[String]) -> usize {
    let index = ask_choice(labels).unwrap_or(0);
    if let Err(err) = stynx_agent::save_main_provider(&labels[index]) {
        tracing::warn!("Could not save the main provider choice: {err}");
    }
    index
}

impl MainProvider {
    pub(crate) fn apply_model_settings(&self, cli: &Cli, config: &Settings) {
        let provider = &self.provider;
        if let Some(ref model) = cli.model { provider.set_model(model); }
        else if let Some(ref model) = config.model
            && stynx_agent::should_apply_model(config, &self.label, model)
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
