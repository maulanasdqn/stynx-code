use stynx_core::Conversation;
use crate::commands::domain::CommandResult;

pub fn run_clear_command() -> CommandResult {
    CommandResult::ReplaceConversation(Conversation::default())
}
