use std::sync::Arc;

use stynx_core::errors::AppResult;
use stynx_core::Conversation;

use crate::sessions::domain::SessionRepository;

pub async fn load_session(
    repo: &Arc<dyn SessionRepository>,
) -> AppResult<Option<Conversation>> {
    repo.load_latest().await
}
