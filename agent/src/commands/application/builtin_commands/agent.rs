use crate::commands::application::command_registry::CommandRegistry;

use super::command_table::{BuiltinCommand, Reply, register_commands};

const AGENT_COMMANDS: &[BuiltinCommand] = &[
    BuiltinCommand {
        name: "/agents",
        description: "Agent management",
        argument_hint: None,
        reply: Reply::Text("Agent management not yet available (Phase 5)"),
    },
    BuiltinCommand {
        name: "/tasks",
        description: "Task management UI",
        argument_hint: None,
        reply: Reply::Text("Task management UI coming in Phase 5"),
    },
    BuiltinCommand {
        name: "/plugin",
        description: "Plugin management",
        argument_hint: None,
        reply: Reply::Text("Plugin management not yet available (Phase 5)"),
    },
    BuiltinCommand {
        name: "/reload-plugins",
        description: "Reload plugins",
        argument_hint: None,
        reply: Reply::Text("Plugin reload not yet available"),
    },
    BuiltinCommand {
        name: "/stickers",
        description: "Sticker reactions",
        argument_hint: None,
        reply: Reply::Text("Sticker reactions not yet available"),
    },
    BuiltinCommand {
        name: "/mcp",
        description: "MCP server management",
        argument_hint: None,
        reply: Reply::Text("MCP server management coming in Phase 4"),
    },
];

pub(super) fn register(registry: &mut CommandRegistry) {
    register_commands(registry, AGENT_COMMANDS);
}
