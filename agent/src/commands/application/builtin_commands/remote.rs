use crate::commands::application::command_registry::CommandRegistry;

use super::command_table::{BuiltinCommand, Reply, register_commands};

const REMOTE_COMMANDS: &[BuiltinCommand] = &[
    BuiltinCommand {
        name: "/remote-setup",
        description: "Remote setup",
        argument_hint: None,
        reply: Reply::Text("Remote setup not yet available (Phase 5)"),
    },
    BuiltinCommand {
        name: "/remote-env",
        description: "Remote environment",
        argument_hint: None,
        reply: Reply::Text("Remote environment not yet available"),
    },
    BuiltinCommand {
        name: "/terminal-setup",
        description: "Terminal setup guide",
        argument_hint: None,
        reply: Reply::Text("Terminal setup guide coming in Phase 5"),
    },
    BuiltinCommand {
        name: "/onboarding",
        description: "Welcome onboarding",
        argument_hint: None,
        reply: Reply::Text("Welcome to stynx-code! Run /help to see available commands."),
    },
];

pub(super) fn register(registry: &mut CommandRegistry) {
    register_commands(registry, REMOTE_COMMANDS);
}
