use crate::commands::application::command_registry::CommandRegistry;

use super::command_table::{ArgumentReply, BuiltinCommand, Reply, register_commands};

const DEV_COMMANDS: &[BuiltinCommand] = &[
    BuiltinCommand {
        name: "/security-review",
        description: "Security-focused code review",
        argument_hint: None,
        reply: Reply::Prompt(
            "Review this codebase for security vulnerabilities. Focus on OWASP Top 10, \
             secrets exposure, injection flaws, and authentication issues. Report findings \
             with severity ratings.",
        ),
    },
    BuiltinCommand {
        name: "/bughunter",
        description: "Enter bug hunting mode",
        argument_hint: None,
        reply: Reply::Prompt(
            "Enter bug hunting mode. Systematically search for bugs, edge cases, and potential \
             issues in the codebase",
        ),
    },
    BuiltinCommand {
        name: "/autofix-pr",
        description: "Auto-fix issues in a PR",
        argument_hint: Some("[pr-number]"),
        reply: Reply::PromptWithArgument(ArgumentReply {
            without_argument: "Review and auto-fix issues in the current PR",
            argument_prefix: "Review and auto-fix issues in PR #",
        }),
    },
    BuiltinCommand {
        name: "/init-verifiers",
        description: "Initialize verifiers",
        argument_hint: None,
        reply: Reply::Text("Verifier initialization not yet available"),
    },
    BuiltinCommand {
        name: "/advisor",
        description: "Coding advisor mode",
        argument_hint: None,
        reply: Reply::Prompt("Enter coding advisor mode. Provide guidance, best practices, and architectural advice"),
    },
    BuiltinCommand {
        name: "/passes",
        description: "Multi-pass processing",
        argument_hint: None,
        reply: Reply::Text("Multi-pass processing not yet available"),
    },
];

pub(super) fn register(registry: &mut CommandRegistry) {
    register_commands(registry, DEV_COMMANDS);
}
