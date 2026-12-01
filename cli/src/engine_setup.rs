use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8};

use stynx_agent::engine::QueryEngine;
use stynx_agent::permission::ConfigAwarePermissionChecker;
use stynx_core::Provider;
use stynx_core::config::Settings;
use stynx_tools::{
    AskUserTool, BashTool, ExitPlanModeTool, FileEditTool, FileWriteTool,
    GlobTool, GrepTool, ReadTool, SharedQuestionBridge, TodoReadTool, TodoWriteTool, ToolRegistry, WebFetchTool,
    WebSearchTool,
};

use crate::infrastructure::agent_tool::{AgentTool, AllInternsTool, ExploreAgentTool, InternTool};
use crate::infrastructure::cli::Cli;
use crate::infrastructure::conductor::AgentRegistry;
use crate::infrastructure::conductor_tools::{ListAgentsTool, SpawnAgentTool, WaitAgentTool};
use crate::infrastructure::interns::build_intern_tools;

pub(crate) struct EngineParts<'a> {
    pub(crate) provider: &'a Arc<dyn Provider>,
    pub(crate) permission: &'a Arc<ConfigAwarePermissionChecker>,
    pub(crate) mode_flag: &'a Arc<AtomicU8>,
    pub(crate) config: &'a Settings,
}

pub(crate) struct EngineSet {
    pub(crate) engine: Arc<QueryEngine>,
    pub(crate) conductor_engine: Arc<QueryEngine>,
    pub(crate) reflect_engine: Arc<QueryEngine>,
    pub(crate) tool_names: Vec<String>,
    pub(crate) intern_tools: Vec<Arc<InternTool>>,
}

impl EngineParts<'_> {
    fn build_engine(&self, registry: Arc<ToolRegistry>) -> QueryEngine {
        QueryEngine::new(
            self.provider.clone(), registry, self.permission.clone(), self.mode_flag.clone(), self.config.hooks.clone(),
        )
    }
}

pub(crate) fn build_base_registry(pause_flag: &Arc<AtomicBool>) -> (ToolRegistry, SharedQuestionBridge) {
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
    (registry, ask_user_bridge_handle)
}

pub(crate) fn build_permission_checker(
    config: &Settings,
    mode_flag: &Arc<AtomicU8>,
    pause_flag: &Arc<AtomicBool>,
) -> Arc<ConfigAwarePermissionChecker> {
    Arc::new(ConfigAwarePermissionChecker::new_with_pause(
        config.permissions.clone(), mode_flag.clone(), pause_flag.clone(),
    ))
}

pub(crate) fn build_engine_set(cli: &Cli, parts: &EngineParts, mut registry: ToolRegistry) -> EngineSet {
    let sub_registry = Arc::new(registry.copy_without(&["agent", "explore"]));
    register_agent_tools(&mut registry, parts, &sub_registry);
    let intern_tools = register_intern_tools(&mut registry, parts, &sub_registry);
    let conductor_engine = build_conductor_engine(parts, sub_registry);
    let reflect_engine = Arc::new(parts.build_engine(Arc::new(ToolRegistry::new())));
    let tool_names = registry.tool_names();
    let engine = build_main_engine(cli, parts, Arc::new(registry));
    EngineSet { engine, conductor_engine, reflect_engine, tool_names, intern_tools }
}

fn register_agent_tools(registry: &mut ToolRegistry, parts: &EngineParts, sub_registry: &Arc<ToolRegistry>) {
    let explore_registry = Arc::new(sub_registry.copy_without(&[
        "bash", "file_write", "file_edit", "ask_user_question", "web_fetch", "web_search", "todo_write", "todo_read",
    ]));
    registry.register(Arc::new(AgentTool::new(
        parts.provider.clone(), sub_registry.clone(), parts.permission.clone(), parts.mode_flag.clone(), parts.config.hooks.clone(),
    )));
    registry.register(Arc::new(ExploreAgentTool::new(
        parts.provider.clone(), explore_registry, parts.permission.clone(), parts.mode_flag.clone(), parts.config.hooks.clone(),
    )));
}

fn register_intern_tools(
    registry: &mut ToolRegistry,
    parts: &EngineParts,
    sub_registry: &Arc<ToolRegistry>,
) -> Vec<Arc<InternTool>> {
    let intern_registry = crate::infrastructure::intern_registry::InternRegistry::new();
    let intern_tools: Vec<Arc<InternTool>> = build_intern_tools(
        parts.config, sub_registry, parts.permission, parts.mode_flag, &parts.config.hooks, &intern_registry,
    );
    for t in &intern_tools {
        registry.register(t.clone());
    }

    if !intern_tools.is_empty() {
        use crate::infrastructure::intern_tools::{InternKillTool, InternStatusTool, InternWaitTool};
        registry.register(Arc::new(InternStatusTool::new(intern_registry.clone())));
        registry.register(Arc::new(InternKillTool::new(intern_registry.clone())));
        registry.register(Arc::new(InternWaitTool::new(intern_registry.clone())));
    }

    if intern_tools.len() >= 2 {
        registry.register(Arc::new(AllInternsTool::new(intern_tools.clone())));
    }
    intern_tools
}

fn build_conductor_engine(parts: &EngineParts, sub_registry: Arc<ToolRegistry>) -> Arc<QueryEngine> {
    let agent_registry = AgentRegistry::new();
    let mut conductor_reg = sub_registry.copy_without(&[]);
    conductor_reg.register(Arc::new(SpawnAgentTool::new(
        parts.provider.clone(), sub_registry, parts.permission.clone(), parts.mode_flag.clone(), parts.config.hooks.clone(), agent_registry.clone(),
    )));
    conductor_reg.register(Arc::new(WaitAgentTool::new(agent_registry.clone())));
    conductor_reg.register(Arc::new(ListAgentsTool::new(agent_registry)));
    Arc::new(parts.build_engine(Arc::new(conductor_reg)))
}

fn build_main_engine(cli: &Cli, parts: &EngineParts, registry: Arc<ToolRegistry>) -> Arc<QueryEngine> {
    let mut engine = parts.build_engine(registry);
    if let Some(mt) = cli.max_turns { engine = engine.with_max_turns(mt); }
    else if let Some(mt) = parts.config.max_turns { engine = engine.with_max_turns(mt); }
    Arc::new(engine)
}
