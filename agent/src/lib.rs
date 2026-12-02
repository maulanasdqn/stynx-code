pub mod agent_tool;
pub mod build;
pub mod git;
pub mod host;
pub mod intern_registry;
pub mod intern_tools;
pub mod interns;
pub mod keys;
pub mod prompt_sections;
pub mod provider;
pub mod system_prompt;
pub mod workspace_bridge;
pub mod engine;
pub mod compact;
pub mod permission;
pub mod sessions;
pub mod commands;
pub mod truncus;

pub use build::{AppHandles, AppOptions, build_app, should_apply_model};
pub use git::{load_git_branch, load_git_status, is_git_repo};
pub use keys::{apply_persisted_keys, remove_provider_key, load_key_file, save_provider_key};
pub use prompt_sections::Environment;
pub use provider::{
    EndpointError, InternSummary, KeySource, ProviderEndpoint, ProviderStatus, ResolvedProvider,
    SettingsFileError, find_model_presets, list_interns, list_interns_current, list_main_providers,
    list_main_providers_for, list_provider_statuses, resolve_provider, save_main_provider,
    save_provider_settings,
};
pub use system_prompt::{build_environment, build_system_prompt};
pub use workspace_bridge::{MessageWorkspaceTool, SharedWorkspaceBridge, WorkspaceBridge};
