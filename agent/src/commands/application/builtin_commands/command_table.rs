use stynx_core::errors::AppResult;

use crate::commands::application::command_registry::{build_local_callback, build_prompt_callback, CommandRegistry};
use crate::commands::domain::{
    CommandAvailability, CommandCallback, CommandDefinition, CommandOutput, CommandSource, CommandType,
};

pub(super) type LocalReply = fn(&str) -> AppResult<CommandOutput>;

#[derive(Clone, Copy)]
pub(super) struct ArgumentReply {
    pub(super) without_argument: &'static str,
    pub(super) argument_prefix: &'static str,
}

#[derive(Clone, Copy)]
pub(super) enum Reply {
    Text(&'static str),
    Prompt(&'static str),
    TextWithArgument(ArgumentReply),
    PromptWithArgument(ArgumentReply),
    Local(LocalReply),
}

pub(super) struct BuiltinCommand {
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) argument_hint: Option<&'static str>,
    pub(super) reply: Reply,
}

pub(super) fn register_commands(registry: &mut CommandRegistry, commands: &[BuiltinCommand]) {
    for command in commands {
        registry.register(build_definition(command));
    }
}

fn build_definition(command: &BuiltinCommand) -> CommandDefinition {
    let (command_type, callback) = build_callback(command.reply);
    CommandDefinition {
        name: command.name.to_string(),
        aliases: vec![],
        description: command.description.to_string(),
        command_type,
        argument_hint: command.argument_hint.map(str::to_string),
        is_hidden: false,
        availability: vec![CommandAvailability::Universal],
        source: CommandSource::Builtin,
        handler: callback,
    }
}

fn build_callback(reply: Reply) -> (CommandType, CommandCallback) {
    match reply {
        Reply::Text(text) => (
            CommandType::Local,
            build_local_callback(move |_args| Ok(CommandOutput::Text(text.to_string()))),
        ),
        Reply::Prompt(text) => (
            CommandType::Prompt,
            build_prompt_callback(move |_args| text.to_string()),
        ),
        Reply::TextWithArgument(argument_reply) => (
            CommandType::Local,
            build_local_callback(move |args| Ok(CommandOutput::Text(build_argument_text(argument_reply, args)))),
        ),
        Reply::PromptWithArgument(argument_reply) => (
            CommandType::Prompt,
            build_prompt_callback(move |args| build_argument_text(argument_reply, args)),
        ),
        Reply::Local(local_reply) => (CommandType::Local, build_local_callback(local_reply)),
    }
}

fn build_argument_text(reply: ArgumentReply, args: &str) -> String {
    if args.is_empty() {
        reply.without_argument.to_string()
    } else {
        format!("{}{args}", reply.argument_prefix)
    }
}
