use crate::commands::domain::CommandResult;

pub fn run_model_command(name: &str) -> CommandResult {
    CommandResult::Output(format!("Model set to: {name}"))
}
