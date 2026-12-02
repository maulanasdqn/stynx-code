mod attachments;
mod events;
mod file_changes;
mod reference_sources;
mod remote;
mod send_queue;
mod session_replay;
mod tool_cards;

use std::collections::HashMap;

use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::{Context, Entity, EventEmitter, SharedString, Task};

use stynx_agent::host::AgentEvent;
use crate::state::app_state::{AppEvent, AppState};
use crate::state::prompt_history::PromptHistory;
use crate::state::references::Reference;

pub use attachments::Attachment;
pub use events::{PermissionPrompt, QuestionPrompt};
pub use file_changes::{ChangeKind, FileChange};
pub use remote::RemoteAgent;
pub use send_queue::{MessageContext, Queued};
pub use tool_cards::ToolCard;

#[derive(Clone)]
pub enum FeedKind {
    User { text: String, images: Vec<Attachment>, reference_count: usize, context: Option<String> },
    Assistant { text: String },
    Thinking { text: String },
    Tool(ToolCard),
    Compact { original_turns: u32 },
}

#[derive(Clone)]
pub struct FeedItem {
    pub id: u64,
    pub kind: FeedKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StreamKind {
    Assistant,
    Thinking,
}

pub enum ChatEvent {
    SetDraft(String),
    AppendDraft(String),
    FocusComposer,
    AgentEdited(String),
    ChangeRecorded,
    RemoteAgentStarted { machine: String, agent: stynx_remote::AgentSummary },
}

pub struct ChatState {
    app: Entity<AppState>,
    feed: Vec<FeedItem>,
    streaming: bool,
    tokens: (u64, u64),
    permission: Option<PermissionPrompt>,
    question: Option<QuestionPrompt>,
    queue: Vec<Queued>,
    attachments: Vec<Attachment>,
    references: Vec<Reference>,
    references_dirty: bool,
    changes: Vec<FileChange>,
    history: PromptHistory,
    stream_kind: Option<StreamKind>,
    current_tool_id: String,
    tool_inputs: HashMap<String, String>,
    next_id: u64,
    generation: u64,
    remote: Option<RemoteAgent>,
    stash: Option<remote::LocalStash>,
    _pump: Task<()>,
    _subscription: gpui_kit::Subscription,
}

impl EventEmitter<ChatEvent> for ChatState {}

impl ChatState {
    pub fn new(
        app: Entity<AppState>,
        events: UnboundedReceiver<AgentEvent>,
        cx: &mut Context<Self>,
    ) -> Self {
        let pump = Self::spawn_event_pump(events, cx);
        let subscription = cx.subscribe(&app, |chat, _, event, cx| match event {
            AppEvent::SessionStarted { workspace_changed: true } => chat.discard_local(cx),
            AppEvent::SessionStarted { .. } => {}
        });
        Self {
            app,
            feed: Vec::new(),
            streaming: false,
            tokens: (0, 0),
            permission: None,
            question: None,
            queue: Vec::new(),
            attachments: Vec::new(),
            references: Vec::new(),
            references_dirty: false,
            changes: Vec::new(),
            history: PromptHistory::default(),
            stream_kind: None,
            current_tool_id: String::new(),
            tool_inputs: HashMap::new(),
            next_id: 0,
            generation: 0,
            remote: None,
            stash: None,
            _pump: pump,
            _subscription: subscription,
        }
    }

    fn spawn_event_pump(events: UnboundedReceiver<AgentEvent>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let mut events = events;
            while let Some(first) = events.next().await {
                let mut batch = vec![first];
                while let Ok(event) = events.try_recv() {
                    batch.push(event);
                }
                let alive = this
                    .update(cx, |chat, cx| {
                        for event in batch {
                            chat.apply_local_event(event, cx);
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
    }

    pub fn feed(&self) -> &[FeedItem] {
        &self.feed
    }

    pub fn is_streaming(&self) -> bool {
        self.streaming
    }

    pub fn tokens(&self) -> (u64, u64) {
        self.tokens
    }

    fn next_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn set_status(&self, status: impl Into<SharedString>, cx: &mut Context<Self>) {
        let status = status.into();
        self.app.update(cx, |app, cx| app.set_status(status, cx));
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.feed.clear();
        self.tokens = (0, 0);
        self.permission = None;
        self.question = None;
        self.changes.clear();
        self.stream_kind = None;
        self.tool_inputs.clear();
        cx.notify();
    }
}
