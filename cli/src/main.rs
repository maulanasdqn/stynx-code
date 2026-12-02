mod engine_setup;
mod infrastructure;
mod logging;
mod provider_choice;
mod remote_command;
mod serve_command;
mod session_start;
mod tui;

use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use clap::Parser;

use stynx_core::config::load_config;
use stynx_core::PermissionMode;

use engine_setup::{EngineParts, EngineSet, build_base_registry, build_engine_set, build_permission_checker};
use infrastructure::app_loop::run_loop;
use infrastructure::cli::{Cli, Command};
use infrastructure::event_renderer::render_error_box;
use infrastructure::oneshot::run_oneshot;
use infrastructure::pipe::run_pipe;
use infrastructure::skills::{Skill, load_skills};
use infrastructure::terminal::{build_environment, build_system_prompt};
use logging::{build_session_id, start_tracing};
use provider_choice::{MainProvider, load_main_provider};
use session_start::{load_startup_conversation, open_session_repo, show_session_start};

async fn run_machine_command(command: Option<&Command>) -> Option<bool> {
    match command? {
        Command::Serve { stdio, agent, workspace, provider } => {
            let options = serve_command::ServeOptions {
                is_stdio: *stdio,
                is_agent: *agent,
                workspace: workspace.clone(),
                provider: provider.clone(),
            };
            Some(serve_command::run_serve_command(options).await)
        }
        Command::Remote { action } => Some(remote_command::run_remote_command(action).await),
    }
}

async fn start_cli() -> Cli {
    let _ = dotenvy::dotenv();
    let cli = Cli::parse();
    start_tracing(&cli);
    if let Some(is_done) = run_machine_command(cli.command.as_ref()).await {
        std::process::exit(if is_done { 0 } else { 1 });
    }
    cli
}

#[tokio::main]
async fn main() {
    let cli = start_cli().await;

    let session_id: String = build_session_id();
    let _entered = tracing::info_span!("stynx", session_id = %session_id).entered();
    tracing::info!(version = %env!("CARGO_PKG_VERSION"), "stynx starting");

    stynx_agent::apply_persisted_keys();
    let config = load_config();

    let mode_flag = Arc::new(AtomicU8::new(PermissionMode::Normal as u8));

    let MainProvider { provider, anthropic: anthropic_handle, .. } = load_main_provider(&cli, &config, &mode_flag);

    let pause_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));

    let (mut registry, ask_user_bridge_handle) = build_base_registry(&pause_flag);

    let cwd = std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_else(|_| ".".into());

    for tool in stynx_tools::load_mcp_tools(&cwd).await { registry.register(tool); }

    let permission = build_permission_checker(&config, &mode_flag, &pause_flag);

    let parts = EngineParts { provider: &provider, permission: &permission, mode_flag: &mode_flag, config: &config };
    let EngineSet { engine, conductor_engine, reflect_engine, tool_names, intern_tools } =
        build_engine_set(&cli, &parts, registry);

    let env = build_environment(cwd.clone(), provider.model_name());
    let loaded_skills = load_skills(&cwd);
    let skill_pairs = build_skill_pairs(&loaded_skills);

    let system_prompt = cli.system.clone().unwrap_or_else(|| {
        build_system_prompt(&env, &tool_names, &skill_pairs, config.commit_attribution)
    });

    if Cli::is_piped() {
        stop_on_error(run_pipe(&engine, system_prompt, cli.prompt.as_deref(), cli.json).await);
        return;
    }

    if let Some(ref prompt) = cli.prompt {
        stop_on_error(run_oneshot(&engine, system_prompt, prompt, cli.json).await);
        return;
    }

    let session_repo = open_session_repo(&cwd);

    show_session_start(&cwd, &provider, &config.hooks).await;

    tracing::debug!("system prompt: {} chars", system_prompt.len());

    let conversation = load_startup_conversation(&session_repo, &system_prompt).await;

    run_loop(engine, conductor_engine, reflect_engine, session_repo, provider, anthropic_handle, config, mode_flag, cwd, system_prompt, conversation, loaded_skills, pause_flag, permission, intern_tools, ask_user_bridge_handle).await;
}

fn build_skill_pairs(skills: &[Skill]) -> Vec<(String, String, Option<String>)> {
    skills.iter()
        .filter(|s| s.user_invocable)
        .map(|s| (s.name.clone(), s.description.clone(), s.when_to_use.clone()))
        .collect()
}

fn stop_on_error(result: Result<(), String>) {
    if let Err(e) = result {
        render_error_box(&e);
        std::process::exit(1);
    }
}
