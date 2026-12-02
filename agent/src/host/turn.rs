use std::sync::{Arc, Mutex as StdMutex, PoisonError};

use stynx_core::{Conversation, Message};
use tokio::sync::Mutex;
use tokio::task::AbortHandle;

use super::event::AgentEvent;
use crate::engine::QueryEngine;
use crate::sessions::SessionRepository;

#[derive(Clone)]
pub struct TurnContext {
    pub engine: Arc<QueryEngine>,
    pub conversation: Arc<Mutex<Conversation>>,
    pub session_repo: Arc<dyn SessionRepository>,
    pub current_session_id: Arc<StdMutex<Option<String>>>,
    pub workspace_path: String,
    pub current_task: Arc<StdMutex<Option<AbortHandle>>>,
}

pub fn run_turn<F>(context: &TurnContext, message: Message, sink: F)
where
    F: Fn(AgentEvent) + Send + Sync + Clone + 'static,
{
    let turn = context.clone();
    let stream_sink = sink.clone();
    let handle = tokio::spawn(async move {
        let mut guard = turn.conversation.lock().await;
        guard.push(message);
        let snapshot = guard.clone();
        let result = turn.engine.run(snapshot, move |event| stream_sink(AgentEvent::from(event))).await;
        match result {
            Ok(updated) => {
                turn.save_session(&guard, &updated).await;
                turn.capture(&updated).await;
                *guard = updated;
            }
            Err(error) => sink(AgentEvent::Error { message: error.to_string() }),
        }
        sink(AgentEvent::Idle);
    });
    *context.current_task.lock().unwrap_or_else(PoisonError::into_inner) = Some(handle.abort_handle());
}

pub fn cancel_turn(context: &TurnContext) {
    if let Some(handle) = context.current_task.lock().unwrap_or_else(PoisonError::into_inner).take() {
        handle.abort();
    }
}

impl TurnContext {
    fn read_session_id(&self) -> Option<String> {
        self.current_session_id.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    async fn save_session(&self, previous: &Conversation, updated: &Conversation) {
        let is_compacted = updated.messages.len() <= previous.messages.len();
        let existing = self.read_session_id();
        if is_compacted
            && let Some(old_id) = &existing
            && let Err(error) = self.session_repo.save(Some(old_id), previous).await
        {
            tracing::warn!("Could not archive the transcript before the compaction: {error}");
        }
        let target = match existing {
            Some(id) if !is_compacted => Some(id),
            _ => self.session_repo.new_session_id().await.ok(),
        };
        match self.session_repo.save(target.as_deref(), updated).await {
            Ok(id) => *self.current_session_id.lock().unwrap_or_else(PoisonError::into_inner) = Some(id),
            Err(error) => tracing::warn!("Could not save the session: {error}"),
        }
    }

    async fn capture(&self, updated: &Conversation) {
        let captured_id = self.read_session_id();
        crate::truncus::capture(captured_id.as_deref(), &self.workspace_path, updated, false).await;
    }
}
