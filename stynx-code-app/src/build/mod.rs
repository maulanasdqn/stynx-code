use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8};

use stynx_code_config::{Settings, load_config};
use stynx_code_engine::QueryEngine;
use stynx_code_memory::{FileSessionRepository, SessionRepository};
use stynx_code_permission::ConfigAwarePermissionChecker;
use stynx_code_provider::AnthropicProvider;
use stynx_code_tools::SharedQuestionBridge;
use stynx_code_types::{PermissionMode, Provider};

use crate::provider::resolve_provider;
use crate::system_prompt::{build_environment, build_system_prompt};

mod model_selection;
mod registry;

pub use model_selection::configured_model_applies;

use model_selection::apply_model_settings;
use registry::{build_registry, register_agents_and_interns};

pub struct AppOptions {
    pub cwd: String,
    pub provider_override: Option<String>,
    pub model_override: Option<String>,
    pub system_override: Option<String>,
}

impl AppOptions {
    pub fn new(cwd: impl Into<String>) -> Self {
        Self {
            cwd: cwd.into(),
            provider_override: None,
            model_override: None,
            system_override: None,
        }
    }
}

pub struct AppHandles {
    pub engine: Arc<QueryEngine>,
    pub provider: Arc<dyn Provider>,
    pub anthropic: Option<Arc<AnthropicProvider>>,
    pub mode_flag: Arc<AtomicU8>,
    pub pause_flag: Arc<AtomicBool>,
    pub permission: Arc<ConfigAwarePermissionChecker>,
    pub ask_user_bridge: SharedQuestionBridge,
    pub session_repo: Arc<dyn SessionRepository>,
    pub system_prompt: String,
    pub model_id: String,
    pub provider_label: String,
    pub workspace_bridge: crate::workspace_bridge::SharedWorkspaceBridge,
    pub config: Settings,
}

pub async fn build_app(options: AppOptions) -> Result<AppHandles, String> {
    crate::keys::apply_persisted_keys();
    let config = load_config();
    let credential = stynx_code_auth::resolve_credential().ok();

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

    let built = build_registry(&options.cwd, &pause_flag).await;
    let ask_user_bridge = built.ask_user_bridge.clone();
    let mut registry = built.registry;

    let permission = Arc::new(ConfigAwarePermissionChecker::new_with_pause(
        config.permissions.clone(),
        mode_flag.clone(),
        pause_flag.clone(),
    ));

    register_agents_and_interns(&mut registry, &provider, &permission, &mode_flag, &config);

    let workspace_bridge: crate::workspace_bridge::SharedWorkspaceBridge =
        std::sync::Arc::new(crate::workspace_bridge::OptionalWorkspaceBridge::new());
    registry.register(std::sync::Arc::new(crate::workspace_bridge::MessageWorkspaceTool::new(
        workspace_bridge.clone(),
    )));

    let tool_names = registry.tool_names();
    let registry = Arc::new(registry);

    let engine = Arc::new(QueryEngine::new(
        provider.clone(),
        registry,
        permission.clone(),
        mode_flag.clone(),
        config.hooks.clone(),
    ));

    let model_id = provider.model_name();
    let mut system_prompt = options.system_override.clone().unwrap_or_else(|| {
        let env = build_environment(options.cwd.clone(), model_id.clone());
        build_system_prompt(&env, &tool_names, &[], config.commit_attribution)
    });

    if let Some(section) = stynx_code_truncus::recall_section(&options.cwd).await {
        system_prompt.push_str("\n\n");
        system_prompt.push_str(&section);
    }

    let session_repo: Arc<dyn SessionRepository> = match FileSessionRepository::new(&options.cwd) {
        Ok(repo) => Arc::new(repo),
        Err(error) => {
            tracing::warn!("failed to init session repository: {error}");
            Arc::new(FileSessionRepository::with_dir(std::path::PathBuf::from(
                ".stynx-code/projects/fallback",
            )))
        }
    };

    Ok(AppHandles {
        engine,
        provider,
        anthropic: resolved.anthropic,
        mode_flag,
        pause_flag,
        permission,
        ask_user_bridge,
        session_repo,
        system_prompt,
        model_id,
        provider_label,
        workspace_bridge,
        config,
    })
}
