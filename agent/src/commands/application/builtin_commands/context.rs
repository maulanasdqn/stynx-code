use crate::commands::application::command_registry::CommandRegistry;

use super::command_table::{ArgumentReply, BuiltinCommand, Reply, register_commands};

const CONTEXT_COMMANDS: &[BuiltinCommand] = &[
    BuiltinCommand {
        name: "/context",
        description: "Show context window usage",
        argument_hint: None,
        reply: Reply::Text("Context window usage information coming in Phase 4"),
    },
    BuiltinCommand {
        name: "/add-dir",
        description: "Add a directory to context",
        argument_hint: Some("[path]"),
        reply: Reply::TextWithArgument(ArgumentReply {
            without_argument: "Usage: /add-dir <path>",
            argument_prefix: "Directory noted for context: ",
        }),
    },
    BuiltinCommand {
        name: "/thinkback",
        description: "Replay thinking process",
        argument_hint: None,
        reply: Reply::Prompt("Replay and explain your thinking process from this conversation"),
    },
    BuiltinCommand {
        name: "/thinkback-play",
        description: "Play thinking replay",
        argument_hint: None,
        reply: Reply::Text("Thinking replay not yet available"),
    },
    BuiltinCommand {
        name: "/summary",
        description: "Summarize conversation session",
        argument_hint: None,
        reply: Reply::Prompt("Provide a concise summary of this conversation session"),
    },
    BuiltinCommand {
        name: "/teleport",
        description: "Teleport to another session",
        argument_hint: Some("[session-id]"),
        reply: Reply::Text("Session teleport not yet available (Phase 5)"),
    },
];

pub(super) fn register(registry: &mut CommandRegistry) {
    register_commands(registry, CONTEXT_COMMANDS);
}
