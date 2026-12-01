use crate::commands::domain::CommandResult;

pub fn run_compact_command() -> CommandResult {
    CommandResult::Output("Compact requires engine integration".to_string())
}
