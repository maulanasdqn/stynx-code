use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use stynx_tools::{QuestionBridge, QuestionRequest};
use tokio::sync::oneshot;

use super::event::AgentEvent;
use crate::build::AppHandles;
use crate::permission::{PromptBridge, PromptChoice, PromptRequest};
use crate::workspace_bridge::{WorkspaceBridge, WorkspaceRequest};

pub type EventSink = Arc<dyn Fn(AgentEvent) -> bool + Send + Sync>;
type ResponderMap<T> = Arc<Mutex<HashMap<u64, oneshot::Sender<T>>>>;

const UNROUTED_WORKSPACE_REPLY: &str = "(no UI connected to route the message)";

#[derive(Clone, Default)]
pub struct Responders {
    prompt: ResponderMap<PromptChoice>,
    question: ResponderMap<Option<String>>,
    workspace: ResponderMap<String>,
}

impl Responders {
    pub fn answer_permission(&self, id: u64, choice: PromptChoice) {
        if let Some(responder) = lock_map(&self.prompt).remove(&id) {
            let _ = responder.send(choice);
        }
    }

    pub fn answer_question(&self, id: u64, answer: Option<String>) {
        if let Some(responder) = lock_map(&self.question).remove(&id) {
            let _ = responder.send(answer);
        }
    }

    pub fn answer_workspace_message(&self, id: u64, reply: String) {
        if let Some(responder) = lock_map(&self.workspace).remove(&id) {
            let _ = responder.send(reply);
        }
    }
}

#[derive(Clone)]
struct BridgeContext {
    sink: EventSink,
    next_id: Arc<AtomicU64>,
}

impl BridgeContext {
    fn send_request<T>(&self, responders: &ResponderMap<T>, responder: oneshot::Sender<T>, build: impl FnOnce(u64) -> AgentEvent) -> Option<oneshot::Sender<T>> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        lock_map(responders).insert(id, responder);
        if (self.sink)(build(id)) {
            return None;
        }
        lock_map(responders).remove(&id)
    }
}

fn lock_map<T>(map: &ResponderMap<T>) -> MutexGuard<'_, HashMap<u64, oneshot::Sender<T>>> {
    map.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn install_bridges(handles: &AppHandles, sink: EventSink) -> Responders {
    let responders = Responders::default();
    let context = BridgeContext { sink, next_id: Arc::new(AtomicU64::new(1)) };
    install_prompt_bridge(handles, context.clone(), responders.prompt.clone());
    install_question_bridge(handles, context.clone(), responders.question.clone());
    install_workspace_bridge(handles, context, responders.workspace.clone());
    responders
}

fn install_prompt_bridge(handles: &AppHandles, context: BridgeContext, responders: ResponderMap<PromptChoice>) {
    let (prompt_bridge, mut requests) = PromptBridge::new();
    handles.permission.install_prompt_bridge(prompt_bridge);
    tokio::spawn(async move {
        while let Some(PromptRequest { tool_name, description, responder }) = requests.recv().await {
            let build = |id| AgentEvent::PermissionRequest { id, tool_name, description };
            if let Some(responder) = context.send_request(&responders, responder, build) {
                let _ = responder.send(PromptChoice::Deny);
            }
        }
    });
}

fn install_question_bridge(handles: &AppHandles, context: BridgeContext, responders: ResponderMap<Option<String>>) {
    let (question_bridge, mut requests) = QuestionBridge::new();
    handles.ask_user_bridge.set(question_bridge);
    tokio::spawn(async move {
        while let Some(QuestionRequest { question, responder }) = requests.recv().await {
            let build = |id| AgentEvent::AskUserRequest { id, question };
            if let Some(responder) = context.send_request(&responders, responder, build) {
                let _ = responder.send(None);
            }
        }
    });
}

fn install_workspace_bridge(handles: &AppHandles, context: BridgeContext, responders: ResponderMap<String>) {
    let (workspace_bridge, mut requests) = WorkspaceBridge::new();
    handles.workspace_bridge.set(workspace_bridge);
    tokio::spawn(async move {
        while let Some(WorkspaceRequest { target, task, responder }) = requests.recv().await {
            let build = |id| AgentEvent::WorkspaceMessageRequest { id, target, task };
            if let Some(responder) = context.send_request(&responders, responder, build) {
                let _ = responder.send(UNROUTED_WORKSPACE_REPLY.to_string());
            }
        }
    });
}
