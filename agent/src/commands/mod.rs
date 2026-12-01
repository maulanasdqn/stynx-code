pub mod application;
pub mod domain;
pub mod infrastructure;

#[cfg(test)]
mod tests;

pub use application::{
    CommandRegistry, run_command, expand_file_references, expand_message_content,
    build_local_callback, parse_command, build_prompt_callback, register_builtin_commands,
};
pub use domain::{
    CommandAvailability, CommandDefinition, CommandOutput, CommandResult, CommandSource,
    CommandType, InputPreprocessor, SlashCommand,
};
pub use infrastructure::FileReferenceExpander;
