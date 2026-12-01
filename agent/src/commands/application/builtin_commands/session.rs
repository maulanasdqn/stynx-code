use crate::commands::application::command_registry::CommandRegistry;

use super::command_table::{ArgumentReply, BuiltinCommand, Reply, register_commands};

const SESSION_COMMANDS: &[BuiltinCommand] = &[
    BuiltinCommand {
        name: "/resume",
        description: "Resume a previous session",
        argument_hint: Some("[session-id]"),
        reply: Reply::Text("Session resume coming in Phase 4"),
    },
    BuiltinCommand {
        name: "/rename",
        description: "Rename current session",
        argument_hint: Some("[name]"),
        reply: Reply::TextWithArgument(ArgumentReply {
            without_argument: "Usage: /rename <name>",
            argument_prefix: "Session renamed to: ",
        }),
    },
    BuiltinCommand {
        name: "/share",
        description: "Share current session",
        argument_hint: None,
        reply: Reply::Text("Session sharing not yet available"),
    },
    BuiltinCommand {
        name: "/insights",
        description: "Analyze session for insights",
        argument_hint: None,
        reply: Reply::Prompt("Analyze this session and provide insights about patterns, efficiency, and suggestions"),
    },
    BuiltinCommand {
        name: "/stats",
        description: "Show session statistics",
        argument_hint: None,
        reply: Reply::Text("Session statistics not yet available"),
    },
    BuiltinCommand {
        name: "/release-notes",
        description: "Show release notes",
        argument_hint: None,
        reply: Reply::Text("Release notes display not yet available"),
    },
];

pub(super) fn register(registry: &mut CommandRegistry) {
    register_commands(registry, SESSION_COMMANDS);
}
