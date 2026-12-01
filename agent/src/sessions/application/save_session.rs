use std::sync::Arc;

use stynx_core::errors::AppResult;
use stynx_core::Conversation;

use crate::sessions::domain::SessionRepository;

pub async fn save_session(
    repo: &Arc<dyn SessionRepository>,
    conversation: &Conversation,
) -> AppResult<String> {
    repo.save(None, conversation).await
}
