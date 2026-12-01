use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8};

use stynx_core::config::Settings;
use crate::permission::ConfigAwarePermissionChecker;
use stynx_tools::{
    AskUserTool, BashTool, ExitPlanModeTool, FileEditTool, FileWriteTool, GlobTool, GrepTool,
    ReadTool, SharedQuestionBridge, TodoReadTool, TodoWriteTool, ToolRegistry, WebFetchTool,
    WebSearchTool,
};
use stynx_core::Provider;

use crate::agent_tool::{AgentTool, AllInternsTool, ExploreAgentTool};
use crate::intern_registry::InternRegistry;
use crate::intern_tools::{InternKillTool, InternStatusTool, InternWaitTool};
use crate::interns::build_intern_tools;

pub(super) fn register_agents_and_interns(
    registry: &mut ToolRegistry,
    provider: &Arc<dyn Provider>,
    permission: &Arc<ConfigAwarePermissionChecker>,
    mode_flag: &Arc<AtomicU8>,
    config: &Settings,
) {
    let sub_registry = Arc::new(registry.copy_without(&["agent", "explore"]));
    let dependencies = AgentDependencies {
        provider,
        permission,
        mode_flag,
        config,
        sub_registry: &sub_registry,
    };
    register_agent_tools(registry, &dependencies);
    register_intern_tools(registry, &dependencies);
}

struct AgentDependencies<'a> {
    provider: &'a Arc<dyn Provider>,
    permission: &'a Arc<ConfigAwarePermissionChecker>,
    mode_flag: &'a Arc<AtomicU8>,
    config: &'a Settings,
    sub_registry: &'a Arc<ToolRegistry>,
}

fn register_agent_tools(registry: &mut ToolRegistry, dependencies: &AgentDependencies) {
    let explore_registry = Arc::new(dependencies.sub_registry.copy_without(&[
        "bash",
        "file_write",
        "file_edit",
        "ask_user_question",
        "web_fetch",
        "web_search",
        "todo_write",
        "todo_read",
    ]));

    registry.register(Arc::new(AgentTool::new(
        dependencies.provider.clone(),
        dependencies.sub_registry.clone(),
        dependencies.permission.clone(),
        dependencies.mode_flag.clone(),
        dependencies.config.hooks.clone(),
    )));
    registry.register(Arc::new(ExploreAgentTool::new(
        dependencies.provider.clone(),
        explore_registry,
        dependencies.permission.clone(),
        dependencies.mode_flag.clone(),
        dependencies.config.hooks.clone(),
    )));
}

fn register_intern_tools(registry: &mut ToolRegistry, dependencies: &AgentDependencies) {
    let config = dependencies.config;
    let intern_registry = InternRegistry::new();
    let intern_tools = build_intern_tools(
        config,
        dependencies.sub_registry,
        dependencies.permission,
        dependencies.mode_flag,
        &config.hooks,
        &intern_registry,
    );
    for tool in &intern_tools {
        registry.register(tool.clone());
    }

    if !intern_tools.is_empty() {
        registry.register(Arc::new(InternStatusTool::new(intern_registry.clone())));
        registry.register(Arc::new(InternKillTool::new(intern_registry.clone())));
        registry.register(Arc::new(InternWaitTool::new(intern_registry.clone())));
    }
    if intern_tools.len() >= 2 {
        registry.register(Arc::new(AllInternsTool::new(intern_tools)));
    }
}

pub(super) struct BuiltRegistry {
    pub(super) registry: ToolRegistry,
    pub(super) ask_user_bridge: SharedQuestionBridge,
}

pub(super) async fn build_registry(cwd: &str, pause_flag: &Arc<AtomicBool>) -> BuiltRegistry {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(BashTool::new()));
    registry.register(Arc::new(ReadTool));
    registry.register(Arc::new(FileWriteTool));
    registry.register(Arc::new(FileEditTool));
    registry.register(Arc::new(GlobTool));
    registry.register(Arc::new(GrepTool));

    let ask_user_tool = Arc::new(AskUserTool::new(pause_flag.clone()));
    let ask_user_bridge = ask_user_tool.bridge_handle();
    registry.register(ask_user_tool);

    registry.register(Arc::new(WebFetchTool));
    registry.register(Arc::new(WebSearchTool));
    registry.register(Arc::new(ExitPlanModeTool::new(pause_flag.clone())));
    registry.register(Arc::new(TodoWriteTool));
    registry.register(Arc::new(TodoReadTool));

    for tool in stynx_tools::load_mcp_tools(cwd).await {
        registry.register(tool);
    }

    for tool in crate::truncus::build_memory_tools(cwd) {
        registry.register(tool);
    }

    BuiltRegistry { registry, ask_user_bridge }
}
