use crate::commands::application::command_registry::CommandRegistry;

use super::command_table::{BuiltinCommand, Reply, register_commands};

const IDE_COMMANDS: &[BuiltinCommand] = &[
    BuiltinCommand {
        name: "/ide",
        description: "IDE integration status",
        argument_hint: None,
        reply: Reply::Text("IDE integration status: not connected (Phase 5)"),
    },
    BuiltinCommand {
        name: "/bridge",
        description: "Bridge mode",
        argument_hint: None,
        reply: Reply::Text("Bridge mode not yet available (Phase 5)"),
    },
    BuiltinCommand {
        name: "/chrome",
        description: "Chrome integration",
        argument_hint: None,
        reply: Reply::Text("Chrome integration not yet available"),
    },
    BuiltinCommand {
        name: "/desktop",
        description: "Desktop integration",
        argument_hint: None,
        reply: Reply::Text("Desktop integration not yet available"),
    },
    BuiltinCommand {
        name: "/mobile",
        description: "Mobile integration",
        argument_hint: None,
        reply: Reply::Text("Mobile integration not yet available"),
    },
];

pub(super) fn register(registry: &mut CommandRegistry) {
    register_commands(registry, IDE_COMMANDS);
}
