use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use stynx_agent::AppHandles;
use stynx_agent::permission::{PromptBridge, PromptChoice, PromptRequest};
use stynx_tools::{QuestionBridge, QuestionRequest};

use crate::application::session::{PromptResponders, QuestionResponders, WorkspaceResponders};
use crate::domain::ui_event::UiEvent;

pub type EventSink = Arc<dyn Fn(UiEvent) -> bool + Send + Sync>;

pub struct BridgeResponders {
    pub prompt: PromptResponders,
    pub question: QuestionResponders,
    pub workspace: WorkspaceResponders,
}

#[derive(Clone)]
struct BridgeContext {
    sink: EventSink,
    next_id: Arc<AtomicU64>,
}

pub fn install(handles: &AppHandles, sink: EventSink) -> BridgeResponders {
    let responders = BridgeResponders {
        prompt: PromptResponders::default(),
        question: QuestionResponders::default(),
        workspace: WorkspaceResponders::default(),
    };
    let context = BridgeContext { sink, next_id: Arc::new(AtomicU64::new(1)) };
    install_prompt_bridge(handles, context.clone(), responders.prompt.clone());
    install_question_bridge(handles, context.clone(), responders.question.clone());
    install_workspace_bridge(handles, context, responders.workspace.clone());
    responders
}

fn install_prompt_bridge(handles: &AppHandles, context: BridgeContext, responders: PromptResponders) {
    let (prompt_bridge, mut prompt_rx) = PromptBridge::new();
    handles.permission.install_prompt_bridge(prompt_bridge);
    let BridgeContext { sink, next_id } = context;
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

fn install_question_bridge(handles: &AppHandles, context: BridgeContext, responders: QuestionResponders) {
    let (question_bridge, mut question_rx) = QuestionBridge::new();
    handles.ask_user_bridge.set(question_bridge);
    let BridgeContext { sink, next_id } = context;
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

fn install_workspace_bridge(handles: &AppHandles, context: BridgeContext, responders: WorkspaceResponders) {
    let (workspace_bridge, mut workspace_rx) = stynx_agent::WorkspaceBridge::new();
    handles.workspace_bridge.set(workspace_bridge);
    let BridgeContext { sink, next_id } = context;
    tokio::spawn(async move {
        while let Some(request) = workspace_rx.recv().await {
            let stynx_agent::workspace_bridge::WorkspaceRequest { target, task, responder } =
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
