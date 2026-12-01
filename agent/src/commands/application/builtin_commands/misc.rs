use stynx_core::errors::AppResult;

use crate::commands::application::command_registry::CommandRegistry;
use crate::commands::domain::CommandOutput;

use super::command_table::{ArgumentReply, BuiltinCommand, Reply, register_commands};

const INTERFACE_COMMANDS: &[BuiltinCommand] = &[
    BuiltinCommand {
        name: "/exit",
        description: "Exit the application",
        argument_hint: None,
        reply: Reply::Local(run_exit_command),
    },
    BuiltinCommand {
        name: "/btw",
        description: "Add a side note",
        argument_hint: Some("[note]"),
        reply: Reply::PromptWithArgument(ArgumentReply {
            without_argument: "The user wants to add a side note but didn't specify one.",
            argument_prefix: "Side note from the user: ",
        }),
    },
    BuiltinCommand {
        name: "/statusline",
        description: "Status line configuration",
        argument_hint: Some("[option]"),
        reply: Reply::Text("Status line configuration not yet available"),
    },
    BuiltinCommand {
        name: "/voice",
        description: "Voice input",
        argument_hint: None,
        reply: Reply::Text("Voice input not yet available (Phase 5)"),
    },
    BuiltinCommand {
        name: "/ctx_viz",
        description: "Context visualization",
        argument_hint: None,
        reply: Reply::Text("Context visualization not yet available"),
    },
    BuiltinCommand {
        name: "/brief",
        description: "Toggle brief mode",
        argument_hint: Some("[mode]"),
        reply: Reply::TextWithArgument(ArgumentReply {
            without_argument: "Brief mode: on",
            argument_prefix: "Brief mode: ",
        }),
    },
];

pub(super) fn register(registry: &mut CommandRegistry) {
    register_commands(registry, INTERFACE_COMMANDS);
}

fn run_exit_command(_args: &str) -> AppResult<CommandOutput> {
    Ok(CommandOutput::Quit)
}
