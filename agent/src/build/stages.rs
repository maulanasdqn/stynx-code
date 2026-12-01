use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8};

use stynx_core::config::{Settings, load_config};
use crate::engine::QueryEngine;
use crate::sessions::{FileSessionRepository, SessionRepository};
use crate::permission::ConfigAwarePermissionChecker;
use stynx_providers::AnthropicProvider;
use stynx_tools::{SharedQuestionBridge, ToolRegistry};
use stynx_core::{PermissionMode, Provider};

use crate::provider::resolve_provider;
use crate::system_prompt::{build_environment, build_system_prompt};

use super::AppOptions;
use super::model_selection::apply_model_settings;
use super::registry::{build_registry, register_agents_and_interns};

pub(super) struct ResolvedSetup {
    pub(super) config: Settings,
    pub(super) mode_flag: Arc<AtomicU8>,
    pub(super) pause_flag: Arc<AtomicBool>,
    pub(super) provider: Arc<dyn Provider>,
    pub(super) provider_label: String,
    pub(super) anthropic: Option<Arc<AnthropicProvider>>,
}

pub(super) struct ToolSetup {
    pub(super) engine: Arc<QueryEngine>,
    pub(super) permission: Arc<ConfigAwarePermissionChecker>,
    pub(super) ask_user_bridge: SharedQuestionBridge,
    pub(super) workspace_bridge: crate::workspace_bridge::SharedWorkspaceBridge,
    pub(super) tool_names: Vec<String>,
}

pub(super) struct PromptSetup {
    pub(super) model_id: String,
    pub(super) system_prompt: String,
}

pub(super) fn resolve_setup(options: &AppOptions) -> Result<ResolvedSetup, String> {
    crate::keys::apply_persisted_keys();
    let config = load_config();
    let credential = stynx_providers::auth::resolve_credential().ok();

    let mode_flag = Arc::new(AtomicU8::new(PermissionMode::Normal as u8));
    let pause_flag = Arc::new(AtomicBool::new(false));

    let resolved = resolve_provider(
        &config,
        credential,
        mode_flag.clone(),
        options.provider_override.as_deref(),
    )?;
    let provider_label = resolved.label.clone();
    let provider = resolved.provider;

    apply_model_settings(&provider, &provider_label, &config, options.model_override.as_deref());

    Ok(ResolvedSetup {
        config,
        mode_flag,
        pause_flag,
        provider,
        provider_label,
        anthropic: resolved.anthropic,
    })
}

pub(super) async fn build_tools(options: &AppOptions, setup: &ResolvedSetup) -> ToolSetup {
    let built = build_registry(&options.cwd, &setup.pause_flag).await;
    let ask_user_bridge = built.ask_user_bridge.clone();
    let mut registry = built.registry;

    let permission = Arc::new(ConfigAwarePermissionChecker::new_with_pause(
        setup.config.permissions.clone(),
        setup.mode_flag.clone(),
        setup.pause_flag.clone(),
    ));

    register_agents_and_interns(&mut registry, &setup.provider, &permission, &setup.mode_flag, &setup.config);

    let workspace_bridge = register_workspace_tool(&mut registry);

    let tool_names = registry.tool_names();
    let registry = Arc::new(registry);

    let engine = Arc::new(QueryEngine::new(
        setup.provider.clone(),
        registry,
        permission.clone(),
        setup.mode_flag.clone(),
        setup.config.hooks.clone(),
    ));

    ToolSetup { engine, permission, ask_user_bridge, workspace_bridge, tool_names }
}

fn register_workspace_tool(registry: &mut ToolRegistry) -> crate::workspace_bridge::SharedWorkspaceBridge {
    let workspace_bridge: crate::workspace_bridge::SharedWorkspaceBridge =
        std::sync::Arc::new(crate::workspace_bridge::OptionalWorkspaceBridge::new());
    registry.register(std::sync::Arc::new(crate::workspace_bridge::MessageWorkspaceTool::new(
        workspace_bridge.clone(),
    )));
    workspace_bridge
}

pub(super) async fn build_prompt_setup(
    options: &AppOptions,
    setup: &ResolvedSetup,
    tool_names: &[String],
) -> PromptSetup {
    let model_id = setup.provider.model_name();
    let mut system_prompt = options.system_override.clone().unwrap_or_else(|| {
        let env = build_environment(options.cwd.clone(), model_id.clone());
        build_system_prompt(&env, tool_names, &[], setup.config.commit_attribution)
    });

    if let Some(section) = crate::truncus::recall_section(&options.cwd).await {
        system_prompt.push_str("\n\n");
        system_prompt.push_str(&section);
    }

    PromptSetup { model_id, system_prompt }
}

pub(super) fn open_session_repository(cwd: &str) -> Arc<dyn SessionRepository> {
    match FileSessionRepository::new(cwd) {
        Ok(repo) => Arc::new(repo),
        Err(error) => {
            tracing::warn!("failed to init session repository: {error}");
            Arc::new(FileSessionRepository::with_dir(std::path::PathBuf::from(
                ".stynx-code/projects/fallback",
            )))
        }
    }
}
