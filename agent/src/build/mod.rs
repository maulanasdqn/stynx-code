use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8};

use stynx_core::config::Settings;
use crate::engine::QueryEngine;
use crate::sessions::SessionRepository;
use crate::permission::ConfigAwarePermissionChecker;
use stynx_providers::AnthropicProvider;
use stynx_tools::SharedQuestionBridge;
use stynx_core::Provider;

mod model_selection;
mod registry;
mod stages;

pub use model_selection::configured_model_applies;

use stages::{build_prompt_setup, build_tools, open_session_repository, resolve_setup};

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
    let setup = resolve_setup(&options)?;
    let tools = build_tools(&options, &setup).await;
    let prompt = build_prompt_setup(&options, &setup, &tools.tool_names).await;
    let session_repo = open_session_repository(&options.cwd);

    Ok(AppHandles {
        engine: tools.engine,
        provider: setup.provider,
        anthropic: setup.anthropic,
        mode_flag: setup.mode_flag,
        pause_flag: setup.pause_flag,
        permission: tools.permission,
        ask_user_bridge: tools.ask_user_bridge,
        session_repo,
        system_prompt: prompt.system_prompt,
        model_id: prompt.model_id,
        provider_label: setup.provider_label,
        workspace_bridge: tools.workspace_bridge,
        config: setup.config,
    })
}
