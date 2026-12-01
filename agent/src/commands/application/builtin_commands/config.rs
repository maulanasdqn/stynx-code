use stynx_core::errors::AppResult;

use crate::commands::application::command_registry::CommandRegistry;
use crate::commands::domain::CommandOutput;

use super::command_table::{ArgumentReply, BuiltinCommand, Reply, register_commands};

const CONFIG_COMMANDS: &[BuiltinCommand] = &[
    BuiltinCommand {
        name: "/color",
        description: "Set or list color schemes",
        argument_hint: Some("[scheme]"),
        reply: Reply::TextWithArgument(ArgumentReply {
            without_argument: "Available color schemes: default, dark, light, solarized, monokai",
            argument_prefix: "Color scheme: ",
        }),
    },
    BuiltinCommand {
        name: "/theme",
        description: "Set or list themes",
        argument_hint: Some("[name]"),
        reply: Reply::TextWithArgument(ArgumentReply {
            without_argument: "Available themes: default, minimal, compact, wide",
            argument_prefix: "Theme: ",
        }),
    },
    BuiltinCommand {
        name: "/output-style",
        description: "Set output style",
        argument_hint: Some("[style]"),
        reply: Reply::TextWithArgument(ArgumentReply {
            without_argument: "Available output styles: default, verbose, quiet, json",
            argument_prefix: "Output style: ",
        }),
    },
    BuiltinCommand {
        name: "/keybindings",
        description: "Show keybinding configuration",
        argument_hint: None,
        reply: Reply::Text("Keybinding configuration not yet available (Phase 5)"),
    },
    BuiltinCommand {
        name: "/privacy-settings",
        description: "Privacy settings",
        argument_hint: None,
        reply: Reply::Text("Privacy settings not yet available"),
    },
    BuiltinCommand {
        name: "/hooks",
        description: "Show hook configuration",
        argument_hint: None,
        reply: Reply::Text("Hook configuration display coming in Phase 4"),
    },
    BuiltinCommand {
        name: "/env",
        description: "Show relevant environment variables",
        argument_hint: None,
        reply: Reply::Local(run_env_command),
    },
];

pub(super) fn register(registry: &mut CommandRegistry) {
    register_commands(registry, CONFIG_COMMANDS);
}

fn run_env_command(_args: &str) -> AppResult<CommandOutput> {
    let mut lines = Vec::new();
    let api_key_set = std::env::var("ANTHROPIC_API_KEY").is_ok();
    lines.push(format!("ANTHROPIC_API_KEY: {}", if api_key_set { "set" } else { "not set" }));
    for (key, value) in std::env::vars() {
        if key.starts_with("CLAUDE_") {
            lines.push(format!("{key}={value}"));
        }
    }
    if lines.len() == 1 {
        lines.push("No CLAUDE_* environment variables set".to_string());
    }
    Ok(CommandOutput::Text(lines.join("\n")))
}
