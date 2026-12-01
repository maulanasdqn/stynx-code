mod infrastructure;
mod logging;
mod provider_choice;
mod session_start;
mod tui;

use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use clap::Parser;

use stynx_core::config::load_config;
use stynx_agent::engine::{QueryEngine, run_session_start_hooks};
use stynx_agent::permission::ConfigAwarePermissionChecker;
use stynx_tools::{
    AskUserTool, BashTool, ExitPlanModeTool, FileEditTool, FileWriteTool,
    GlobTool, GrepTool, ReadTool, TodoReadTool, TodoWriteTool, ToolRegistry, WebFetchTool,
    WebSearchTool,
};
use stynx_core::PermissionMode;

use infrastructure::agent_tool::{AgentTool, AllInternsTool, ExploreAgentTool, InternTool};
use infrastructure::app_loop::run_loop;
use infrastructure::cli::Cli;
use infrastructure::conductor::AgentRegistry;
use infrastructure::conductor_tools::{ListAgentsTool, SpawnAgentTool, WaitAgentTool};
use infrastructure::event_renderer::render_error_box;
use infrastructure::interns::build_intern_tools;
use infrastructure::oneshot::run_oneshot;
use infrastructure::pipe::run_pipe;
use infrastructure::skills::load_skills;
use infrastructure::terminal::{DIM, RESET, build_environment, build_system_prompt, show_banner};
use logging::{build_session_id, start_tracing};
use provider_choice::{MainProvider, build_main_provider, resolve_main_provider};
use session_start::{load_startup_conversation, open_session_repo};

#[tokio::main]
async fn main() {

    let _ = dotenvy::dotenv();

    let cli = Cli::parse();

    start_tracing(&cli);

    let session_id: String = build_session_id();
    let _entered = tracing::info_span!("stynx", session_id = %session_id).entered();
    tracing::info!(version = %env!("CARGO_PKG_VERSION"), "stynx starting");

    stynx_agent::apply_persisted_keys();
    let config = load_config();
    let credential = stynx_providers::auth::resolve_credential().ok();

    let mode_flag = Arc::new(AtomicU8::new(PermissionMode::Normal as u8));

    let picked = resolve_main_provider(&cli, &config, credential.is_some());
    let main_provider = build_main_provider(picked, &credential, &mode_flag);
    main_provider.apply_model_settings(&cli, &config);
    main_provider.apply_effort(&cli, &config);
    let MainProvider { provider, anthropic: anthropic_handle, .. } = main_provider;

    let pause_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));

    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(BashTool::new()));
    registry.register(Arc::new(ReadTool));
    registry.register(Arc::new(FileWriteTool));
    registry.register(Arc::new(FileEditTool));
    registry.register(Arc::new(GlobTool));
    registry.register(Arc::new(GrepTool));
    let ask_user_tool = Arc::new(AskUserTool::new(pause_flag.clone()));
    let ask_user_bridge_handle = ask_user_tool.bridge_handle();
    registry.register(ask_user_tool.clone());
    registry.register(Arc::new(WebFetchTool));
    registry.register(Arc::new(WebSearchTool));
    registry.register(Arc::new(ExitPlanModeTool::new(pause_flag.clone())));
    registry.register(Arc::new(TodoWriteTool));
    registry.register(Arc::new(TodoReadTool));

    let cwd = std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_else(|_| ".".into());

    for tool in stynx_tools::load_mcp_tools(&cwd).await { registry.register(tool); }

    let permission = Arc::new(ConfigAwarePermissionChecker::new_with_pause(
        config.permissions.clone(), mode_flag.clone(), pause_flag.clone(),
    ));

    let sub_registry = Arc::new(registry.copy_without(&["agent", "explore"]));
    let explore_registry = Arc::new(sub_registry.copy_without(&[
        "bash", "file_write", "file_edit", "ask_user_question", "web_fetch", "web_search", "todo_write", "todo_read",
    ]));

    let agent_registry = AgentRegistry::new();
    let mut conductor_reg = sub_registry.copy_without(&[]);

    registry.register(Arc::new(AgentTool::new(
        provider.clone(), sub_registry.clone(), permission.clone(), mode_flag.clone(), config.hooks.clone(),
    )));
    registry.register(Arc::new(ExploreAgentTool::new(
        provider.clone(), explore_registry, permission.clone(), mode_flag.clone(), config.hooks.clone(),
    )));

    let intern_registry = infrastructure::intern_registry::InternRegistry::new();
    let intern_tools: Vec<Arc<InternTool>> = build_intern_tools(
        &config, &sub_registry, &permission, &mode_flag, &config.hooks, &intern_registry,
    );
    for t in &intern_tools {
        registry.register(t.clone());
    }

    if !intern_tools.is_empty() {
        use infrastructure::intern_tools::{InternKillTool, InternStatusTool, InternWaitTool};
        registry.register(Arc::new(InternStatusTool::new(intern_registry.clone())));
        registry.register(Arc::new(InternKillTool::new(intern_registry.clone())));
        registry.register(Arc::new(InternWaitTool::new(intern_registry.clone())));
    }

    if intern_tools.len() >= 2 {
        registry.register(Arc::new(AllInternsTool::new(intern_tools.clone())));
    }
    conductor_reg.register(Arc::new(SpawnAgentTool::new(
        provider.clone(), sub_registry, permission.clone(), mode_flag.clone(), config.hooks.clone(), agent_registry.clone(),
    )));
    conductor_reg.register(Arc::new(WaitAgentTool::new(agent_registry.clone())));
    conductor_reg.register(Arc::new(ListAgentsTool::new(agent_registry)));
    let conductor_engine = Arc::new(QueryEngine::new(
        provider.clone(), Arc::new(conductor_reg), permission.clone(), mode_flag.clone(), config.hooks.clone(),
    ));

    let reflect_engine = Arc::new(QueryEngine::new(
        provider.clone(), Arc::new(ToolRegistry::new()), permission.clone(), mode_flag.clone(), config.hooks.clone(),
    ));

    let tool_names = registry.tool_names();
    let registry = Arc::new(registry);
    let engine = {
        let mut e = QueryEngine::new(provider.clone(), registry, permission.clone(), mode_flag.clone(), config.hooks.clone());
        if let Some(mt) = cli.max_turns { e = e.with_max_turns(mt); }
        else if let Some(mt) = config.max_turns { e = e.with_max_turns(mt); }
        Arc::new(e)
    };

    let env = build_environment(cwd.clone(), provider.model_name());
    let loaded_skills = load_skills(&cwd);
    let skill_pairs: Vec<(String, String, Option<String>)> = loaded_skills.iter()
        .filter(|s| s.user_invocable)
        .map(|s| (s.name.clone(), s.description.clone(), s.when_to_use.clone()))
        .collect();

    let system_prompt = cli.system.clone().unwrap_or_else(|| {
        build_system_prompt(&env, &tool_names, &skill_pairs, config.commit_attribution)
    });

    if Cli::is_piped() {
        if let Err(e) = run_pipe(&engine, system_prompt, cli.prompt.as_deref(), cli.json).await {
            render_error_box(&e);
            std::process::exit(1);
        }
        return;
    }

    if let Some(ref prompt) = cli.prompt {
        if let Err(e) = run_oneshot(&engine, system_prompt, prompt, cli.json).await {
            render_error_box(&e);
            std::process::exit(1);
        }
        return;
    }

    let session_repo = open_session_repo(&cwd);

    let session_start_out = run_session_start_hooks(&config.hooks).await;
    let model_id = provider.model_name();
    show_banner(&cwd, &model_id);
    if !session_start_out.is_empty() { println!("  {DIM}{session_start_out}{RESET}\n"); }

    tracing::debug!("system prompt: {} chars", system_prompt.len());

    let conversation = load_startup_conversation(&session_repo, &system_prompt).await;

    run_loop(engine, conductor_engine, reflect_engine, session_repo, provider, anthropic_handle, config, mode_flag, cwd, system_prompt, conversation, loaded_skills, pause_flag, permission, intern_tools, ask_user_bridge_handle).await;
}
