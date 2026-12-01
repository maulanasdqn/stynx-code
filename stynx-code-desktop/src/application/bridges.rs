use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use stynx_code_app::AppHandles;
use stynx_code_permission::{PromptBridge, PromptChoice, PromptRequest};
use stynx_code_tools::{QuestionBridge, QuestionRequest};

use crate::application::session::{PromptResponders, QuestionResponders, WorkspaceResponders};
use crate::domain::ui_event::UiEvent;

/// Delivers an event to the UI; returns false once the UI has gone away.
pub type EventSink = Arc<dyn Fn(UiEvent) -> bool + Send + Sync>;

pub struct BridgeResponders {
    pub prompt: PromptResponders,
    pub question: QuestionResponders,
    pub workspace: WorkspaceResponders,
}

/// Routes the engine's permission, ask-user and workspace-message requests to
/// the UI. Each request is parked under an id until the UI answers it; when
/// the UI is gone the request is answered with a safe default at once.
pub fn install(handles: &AppHandles, sink: EventSink) -> BridgeResponders {
    let responders = BridgeResponders {
        prompt: PromptResponders::default(),
        question: QuestionResponders::default(),
        workspace: WorkspaceResponders::default(),
    };
    let next_id = Arc::new(AtomicU64::new(1));

    let (prompt_bridge, mut prompt_rx) = PromptBridge::new();
    handles.permission.install_prompt_bridge(prompt_bridge);
    {
        let sink = sink.clone();
        let responders = responders.prompt.clone();
        let next_id = next_id.clone();
        tokio::spawn(async move {
            while let Some(request) = prompt_rx.recv().await {
                let PromptRequest { tool_name, description, responder } = request;
                let id = next_id.fetch_add(1, Ordering::Relaxed);
                responders.lock().unwrap().insert(id, responder);
                if !sink(UiEvent::PermissionRequest { id, tool_name, description })
                    && let Some(responder) = responders.lock().unwrap().remove(&id)
                {
                    let _ = responder.send(PromptChoice::Deny);
                }
            }
        });
    }

    let (question_bridge, mut question_rx) = QuestionBridge::new();
    handles.ask_user_bridge.set(question_bridge);
    {
        let sink = sink.clone();
        let responders = responders.question.clone();
        let next_id = next_id.clone();
        tokio::spawn(async move {
            while let Some(request) = question_rx.recv().await {
                let QuestionRequest { question, responder } = request;
                let id = next_id.fetch_add(1, Ordering::Relaxed);
                responders.lock().unwrap().insert(id, responder);
                if !sink(UiEvent::AskUserRequest { id, question })
                    && let Some(responder) = responders.lock().unwrap().remove(&id)
                {
                    let _ = responder.send(None);
                }
            }
        });
    }

    let (workspace_bridge, mut workspace_rx) = stynx_code_app::WorkspaceBridge::new();
    handles.workspace_bridge.set(workspace_bridge);
    {
        let responders = responders.workspace.clone();
        tokio::spawn(async move {
            while let Some(request) = workspace_rx.recv().await {
                let stynx_code_app::workspace_bridge::WorkspaceRequest { target, task, responder } =
                    request;
                let id = next_id.fetch_add(1, Ordering::Relaxed);
                responders.lock().unwrap().insert(id, responder);
                if !sink(UiEvent::WorkspaceMessageRequest { id, target, task })
                    && let Some(responder) = responders.lock().unwrap().remove(&id)
                {
                    let _ = responder.send("(no UI connected to route the message)".to_string());
                }
            }
        });
    }

    responders
}
