use crate::commands::application::command_registry::CommandRegistry;

use super::command_table::{BuiltinCommand, Reply, register_commands};

const AUTH_COMMANDS: &[BuiltinCommand] = &[
    BuiltinCommand {
        name: "/extra-usage",
        description: "Extra usage information",
        argument_hint: None,
        reply: Reply::Text("Extra usage information not yet available"),
    },
    BuiltinCommand {
        name: "/rate-limit-options",
        description: "Rate limit options",
        argument_hint: None,
        reply: Reply::Text("Rate limit options not yet available"),
    },
    BuiltinCommand {
        name: "/upgrade",
        description: "Manage your plan",
        argument_hint: None,
        reply: Reply::Text("Visit claude.ai/settings to manage your plan"),
    },
    BuiltinCommand {
        name: "/install-github-app",
        description: "Install GitHub App",
        argument_hint: None,
        reply: Reply::Text("GitHub App installation guide coming in Phase 5"),
    },
    BuiltinCommand {
        name: "/install-slack-app",
        description: "Install Slack App",
        argument_hint: None,
        reply: Reply::Text("Slack App installation guide coming in Phase 5"),
    },
    BuiltinCommand {
        name: "/feedback",
        description: "Submit feedback",
        argument_hint: None,
        reply: Reply::Text("Submit feedback at https://github.com/anthropics/claude-code/issues"),
    },
];

pub(super) fn register(registry: &mut CommandRegistry) {
    register_commands(registry, AUTH_COMMANDS);
}
