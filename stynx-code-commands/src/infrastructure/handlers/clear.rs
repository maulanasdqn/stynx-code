use stynx_code_types::Conversation;
use crate::domain::CommandResult;

pub fn run_clear_command() -> CommandResult {
    CommandResult::ReplaceConversation(Conversation::default())
}
