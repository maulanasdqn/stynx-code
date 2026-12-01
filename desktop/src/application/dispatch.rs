use std::sync::{Arc, Mutex as StdMutex};

use stynx_agent::sessions::SessionRepository;
use stynx_core::{Conversation, Message};

use crate::application::session::Session;
use crate::domain::ui_event::UiEvent;

struct TurnStore {
    session_repo: Arc<dyn SessionRepository>,
    current_session_id: Arc<StdMutex<Option<String>>>,
    workspace_path: String,
}

pub fn dispatch<F>(session: Arc<Session>, message: Message, sink: F)
where
    F: Fn(UiEvent) + Send + Sync + Clone + 'static,
{
    let engine = session.engine.clone();
    let conversation = session.conversation.clone();
    let store = TurnStore {
        session_repo: session.session_repo.clone(),
        current_session_id: session.current_session_id.clone(),
        workspace_path: session.workspace_path.clone(),
    };
    let stream_sink = sink.clone();

    let handle = tokio::spawn(async move {
        let mut guard = conversation.lock().await;
        guard.push(message);
        let snapshot = guard.clone();

        let result = engine
            .run(snapshot, move |event| stream_sink(UiEvent::from(event)))
            .await;

        match result {
            Ok(updated) => {
                store.save_session(&guard, &updated).await;
                store.capture(&updated).await;
                *guard = updated;
                sink(UiEvent::Idle);
            }
            Err(error) => {
                sink(UiEvent::Error { message: error.to_string() });
                sink(UiEvent::Idle);
            }
        }
    });

    *session.current_task.lock().unwrap() = Some(handle.abort_handle());
}

impl TurnStore {
    async fn save_session(&self, previous: &Conversation, updated: &Conversation) {
        let compacted_mid_run = updated.messages.len() <= previous.messages.len();
        let existing = self.current_session_id.lock().unwrap().clone();
        if compacted_mid_run
            && let Some(old_id) = &existing
            && let Err(error) = self.session_repo.save(Some(old_id), previous).await
        {
            tracing::warn!("transcript archive before compact failed: {error}");
        }
        let target = match existing {
            Some(id) if !compacted_mid_run => Some(id),
            _ => self.session_repo.new_session_id().await.ok(),
        };
        match self.session_repo.save(target.as_deref(), updated).await {
            Ok(id) => *self.current_session_id.lock().unwrap() = Some(id),
            Err(error) => tracing::warn!("session save failed: {error}"),
        }
    }

    async fn capture(&self, updated: &Conversation) {
        let captured_id = self.current_session_id.lock().unwrap().clone();
        stynx_agent::truncus::capture(
            captured_id.as_deref(),
            &self.workspace_path,
            updated,
            false,
        )
        .await;
    }
}
