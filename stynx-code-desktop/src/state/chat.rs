use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine as _;
use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::{
    Context, Entity, EventEmitter, Image, ImageFormat, PathPromptOptions, SharedString, Task,
};
use stynx_code_permission::PromptChoice;

use crate::application::dispatch::dispatch;
use crate::application::session::user_message;
use crate::domain::models::{ImagePayload, Turn};
use crate::domain::ui_event::UiEvent;
use crate::runtime;
use crate::state::app_state::{AppEvent, AppState};
use crate::state::diff::{self, DiffLine, LineKind};
use crate::state::prompt_history::PromptHistory;
use crate::state::qa::{self, QaQuestion};
use crate::state::references::{self, Reference};
use crate::state::tool_title::{input_field, title_for};

const TOOL_DETAIL_CHARS: usize = 2000;
const HIDDEN_TOOLS: [&str; 1] = ["ask_user_question"];
const MAX_FILE_BYTES: usize = 512 * 1024;
const MAX_FETCH_BYTES: usize = 2 * 1024 * 1024;
const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

#[derive(Clone)]
pub struct Attachment {
    pub id: u64,
    pub payload: ImagePayload,
    pub image: Arc<Image>,
}

impl Attachment {
    pub fn decode(id: u64, payload: ImagePayload) -> Option<Self> {
        let bytes = base64::engine::general_purpose::STANDARD.decode(&payload.data).ok()?;
        let format = match payload.media_type.as_str() {
            "image/jpeg" => ImageFormat::Jpeg,
            "image/gif" => ImageFormat::Gif,
            "image/webp" => ImageFormat::Webp,
            _ => ImageFormat::Png,
        };
        Some(Self { id, payload, image: Arc::new(Image::from_bytes(format, bytes)) })
    }

    fn from_image(id: u64, image: &Image) -> Option<Self> {
        let media_type = match image.format {
            ImageFormat::Png => "image/png",
            ImageFormat::Jpeg => "image/jpeg",
            ImageFormat::Gif => "image/gif",
            ImageFormat::Webp => "image/webp",
            _ => return None,
        };
        let payload = ImagePayload {
            media_type: media_type.into(),
            data: base64::engine::general_purpose::STANDARD.encode(&image.bytes),
        };
        Some(Self { id, payload, image: Arc::new(Image::from_bytes(image.format, image.bytes.clone())) })
    }
}

#[derive(Clone, Debug)]
pub struct ToolCard {
    pub tool_id: String,
    pub name: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub detail: String,
    pub running: bool,
    pub is_error: bool,
    pub badge: Option<char>,
    pub stat: Option<String>,
}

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

#[derive(Clone, Debug)]
pub struct PermissionPrompt {
    pub id: u64,
    pub tool_name: String,
    pub description: String,
}

#[derive(Clone, Debug)]
pub struct QuestionPrompt {
    pub id: u64,
    pub question: String,
    pub qa: Option<Vec<QaQuestion>>,
}

/// Prompt text prepended to a message, with a short label for the bubble —
/// the editor selection the Code-mode agent panel sends along.
#[derive(Clone, Debug, PartialEq)]
pub struct MessageContext {
    pub label: String,
    pub prompt: String,
}

#[derive(Clone)]
pub struct Queued {
    pub text: String,
    pub images: Vec<Attachment>,
    pub context: Option<MessageContext>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Write,
    Edit,
}

#[derive(Clone)]
pub struct FileChange {
    pub id: u64,
    pub path: String,
    pub name: String,
    pub kind: ChangeKind,
    pub diff: Option<Vec<DiffLine>>,
    pub lines: Option<Vec<String>>,
    pub adds: usize,
    pub removes: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StreamKind {
    Assistant,
    Thinking,
}

pub enum ChatEvent {
    /// Replace the composer text.
    SetDraft(String),
    /// Append a block to the composer text.
    AppendDraft(String),
    FocusComposer,
    /// The agent wrote `path` (absolute or workspace-relative).
    AgentEdited(String),
    /// A change was recorded; the files panel should reveal it.
    ChangeRecorded,
}

/// The conversation transcript and everything that feeds it: engine events,
/// the outgoing message queue, attachments, reference documents and the
/// files the agent changed.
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
    _pump: Task<()>,
    _subscription: gpui_kit::Subscription,
}

impl EventEmitter<ChatEvent> for ChatState {}

impl ChatState {
    pub fn new(
        app: Entity<AppState>,
        events: UnboundedReceiver<UiEvent>,
        cx: &mut Context<Self>,
    ) -> Self {
        let pump = cx.spawn(async move |this, cx| {
            let mut events = events;
            while let Some(first) = events.next().await {
                let mut batch = vec![first];
                while let Ok(event) = events.try_recv() {
                    batch.push(event);
                }
                let alive = this
                    .update(cx, |chat, cx| {
                        for event in batch {
                            chat.reduce(event, cx);
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        });
        let subscription = cx.subscribe(&app, |chat, _, event, cx| match event {
            AppEvent::SessionStarted { workspace_changed: true } => chat.reset(cx),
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
            _pump: pump,
            _subscription: subscription,
        }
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

    pub fn permission(&self) -> Option<&PermissionPrompt> {
        self.permission.as_ref()
    }

    pub fn question(&self) -> Option<&QuestionPrompt> {
        self.question.as_ref()
    }

    pub fn queue(&self) -> &[Queued] {
        &self.queue
    }

    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    pub fn references(&self) -> &[Reference] {
        &self.references
    }

    pub fn changes(&self) -> &[FileChange] {
        &self.changes
    }

    /// Whether the typing indicator shows: a turn is running and no text has
    /// started streaming for it yet.
    pub fn awaiting_first_token(&self) -> bool {
        self.streaming
            && self.permission.is_none()
            && self.question.is_none()
            && !matches!(
                self.feed.last().map(|item| &item.kind),
                Some(FeedKind::Assistant { text } | FeedKind::Thinking { text }) if !text.is_empty()
            )
    }

    fn next_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn set_status(&self, status: impl Into<SharedString>, cx: &mut Context<Self>) {
        let status = status.into();
        self.app.update(cx, |app, cx| app.set_status(status, cx));
    }

    /// Bumped whenever the transcript is replaced wholesale, so views drop
    /// what they cached about the old rows.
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

    // ----- engine events ---------------------------------------------------

    fn reduce(&mut self, event: UiEvent, cx: &mut Context<Self>) {
        if !matches!(event, UiEvent::RetryNotice { .. })
            && self.app.read(cx).status().starts_with("Overloaded")
        {
            self.set_status("Thinking…", cx);
        }
        match event {
            UiEvent::TextDelta { text } => self.append_delta(StreamKind::Assistant, &text),
            UiEvent::ThinkingDelta { text } => self.append_delta(StreamKind::Thinking, &text),
            UiEvent::ToolStart { name, id } => self.start_tool(name, id),
            UiEvent::ToolInput { json_chunk } => self.accumulate_tool_input(&json_chunk),
            UiEvent::ToolOutput { name, chunk } => {
                self.update_tool(&name, |tool| {
                    tool.detail.push_str(&chunk);
                    tail(&mut tool.detail, TOOL_DETAIL_CHARS);
                });
            }
            UiEvent::ToolResult { name, output, is_error } => {
                self.finish_tool(&name, &output, is_error, cx)
            }
            UiEvent::Usage { input_tokens, output_tokens } => {
                self.tokens = (input_tokens, output_tokens)
            }
            UiEvent::PermissionRequest { id, tool_name, description } => {
                self.permission = Some(PermissionPrompt { id, tool_name, description })
            }
            UiEvent::AskUserRequest { id, question } => {
                let qa = qa::parse(&question);
                self.question = Some(QuestionPrompt { id, question, qa });
            }
            UiEvent::WorkspaceMessageRequest { id, .. } => {
                if let Some(session) = self.app.read(cx).session() {
                    session.respond_workspace_message(
                        id,
                        "(workspace routing is not available in the desktop app yet)".into(),
                    );
                }
            }
            UiEvent::RetryNotice { attempt, max_attempts, delay_ms, .. } => self.set_status(
                format!(
                    "Overloaded — retry {attempt}/{max_attempts} in {}s",
                    (delay_ms as f64 / 1000.0).round()
                ),
                cx,
            ),
            UiEvent::Error { message } => {
                self.stream_kind = None;
                let id = self.next_id();
                self.feed.push(FeedItem { id, kind: FeedKind::Assistant { text: format!("⚠️ {message}") } });
            }
            UiEvent::Compacted { original_turns } => {
                self.stream_kind = None;
                let id = self.next_id();
                self.feed.push(FeedItem { id, kind: FeedKind::Compact { original_turns } });
            }
            UiEvent::ModeChanged { mode } => {
                self.app.update(cx, |app, cx| app.mode_changed_by_engine(&mode, cx))
            }
            UiEvent::Idle => self.handle_idle(cx),
            UiEvent::TurnComplete
            | UiEvent::HookOutput { .. }
            | UiEvent::SubAgentProgress { .. }
            | UiEvent::SubAgentDone { .. } => {}
        }
    }

    fn handle_idle(&mut self, cx: &mut Context<Self>) {
        self.streaming = false;
        self.stream_kind = None;
        if self.app.read(cx).status() == "Thinking…" {
            self.set_status("Ready", cx);
        }
        self.app.update(cx, |app, cx| app.refresh_sessions(cx));
        self.drain_queue(cx);
    }

    fn append_delta(&mut self, kind: StreamKind, delta: &str) {
        if self.stream_kind == Some(kind)
            && let Some(last) = self.feed.last_mut()
        {
            match (&mut last.kind, kind) {
                (FeedKind::Assistant { text }, StreamKind::Assistant)
                | (FeedKind::Thinking { text }, StreamKind::Thinking) => {
                    text.push_str(delta);
                    return;
                }
                _ => {}
            }
        }
        if delta.trim().is_empty() {
            return;
        }
        self.stream_kind = Some(kind);
        let id = self.next_id();
        let text = delta.to_string();
        let kind = match kind {
            StreamKind::Assistant => FeedKind::Assistant { text },
            StreamKind::Thinking => FeedKind::Thinking { text },
        };
        self.feed.push(FeedItem { id, kind });
    }

    fn start_tool(&mut self, name: String, id: String) {
        self.stream_kind = None;
        self.current_tool_id = id.clone();
        self.tool_inputs.insert(id.clone(), String::new());
        if HIDDEN_TOOLS.contains(&name.as_str()) {
            return;
        }
        let item_id = self.next_id();
        self.feed.push(FeedItem {
            id: item_id,
            kind: FeedKind::Tool(ToolCard {
                tool_id: id,
                title: name.clone(),
                name,
                subtitle: None,
                detail: String::new(),
                running: true,
                is_error: false,
                badge: None,
                stat: None,
            }),
        });
    }

    fn accumulate_tool_input(&mut self, chunk: &str) {
        if self.current_tool_id.is_empty() {
            return;
        }
        let buffer = self.tool_inputs.entry(self.current_tool_id.clone()).or_default();
        buffer.push_str(chunk);
        let buffer = buffer.clone();
        let tool_id = self.current_tool_id.clone();
        let Some(tool) = self.feed.iter_mut().rev().find_map(|item| match &mut item.kind {
            FeedKind::Tool(tool) if tool.tool_id == tool_id => Some(tool),
            _ => None,
        }) else {
            return;
        };
        if tool.name == "message_workspace" {
            if let Some(target) = input_field(&buffer, &["target"]) {
                tool.title = target;
            }
            if let Some(task) = input_field(&buffer, &["task"]) {
                tool.subtitle = Some(task);
            }
        } else if let Some(title) = title_for(&tool.name, &buffer) {
            tool.title = title;
        }
    }

    fn update_tool(&mut self, name: &str, mutate: impl FnOnce(&mut ToolCard)) -> Option<String> {
        let index = self
            .feed
            .iter()
            .rposition(|item| matches!(&item.kind, FeedKind::Tool(t) if t.running && t.name == name))
            .or_else(|| {
                self.feed
                    .iter()
                    .rposition(|item| matches!(&item.kind, FeedKind::Tool(t) if t.name == name))
            })?;
        let FeedKind::Tool(tool) = &mut self.feed[index].kind else { return None };
        mutate(tool);
        Some(tool.tool_id.clone())
    }

    fn finish_tool(&mut self, name: &str, output: &str, is_error: bool, cx: &mut Context<Self>) {
        let completed = self.update_tool(name, |tool| {
            tool.running = false;
            tool.is_error = is_error;
            if tool.detail.is_empty() {
                tool.detail = output.chars().take(TOOL_DETAIL_CHARS).collect();
            }
            apply_badge(tool, output);
        });
        if !is_error
            && matches!(name, "file_write" | "file_edit")
            && let Some(tool_id) = completed
        {
            let input = self.tool_inputs.get(&tool_id).cloned().unwrap_or_default();
            self.record_file_change(name, &input, cx);
        }
        self.stream_kind = None;
    }

    // ----- file changes ----------------------------------------------------

    fn record_file_change(&mut self, tool: &str, input: &str, cx: &mut Context<Self>) {
        let Ok(args) = serde_json::from_str::<serde_json::Value>(input) else { return };
        let Some(path) = args["file_path"].as_str().or_else(|| args["path"].as_str()) else {
            return;
        };
        let path = path.to_string();
        cx.emit(ChatEvent::AgentEdited(path.clone()));

        if tool == "file_edit"
            && let (Some(old), Some(new)) = (args["old_string"].as_str(), args["new_string"].as_str())
        {
            let old: Vec<&str> = old.split('\n').collect();
            let new: Vec<&str> = new.split('\n').collect();
            let lines = diff::compute(&old, &new);
            let adds = lines.iter().filter(|line| line.kind == LineKind::Added).count();
            let removes = lines.iter().filter(|line| line.kind == LineKind::Removed).count();
            self.push_change(path, ChangeKind::Edit, Some(lines), None, adds, removes, cx);
            return;
        }

        if tool == "file_write" {
            let read_path = path.clone();
            cx.spawn(async move |this, cx| {
                let content = runtime::blocking(move || read_capped(&read_path)).await;
                this.update(cx, |chat, cx| {
                    let lines: Vec<String> = match content {
                        Ok(text) => text.split('\n').map(str::to_string).collect(),
                        Err(_) => Vec::new(),
                    };
                    let adds = lines.len();
                    chat.push_change(path, ChangeKind::Write, None, Some(lines), adds, 0, cx);
                })
                .ok();
            })
            .detach();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_change(
        &mut self,
        path: String,
        kind: ChangeKind,
        diff: Option<Vec<DiffLine>>,
        lines: Option<Vec<String>>,
        adds: usize,
        removes: usize,
        cx: &mut Context<Self>,
    ) {
        let id = self.next_id();
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        self.changes.push(FileChange { id, path, name, kind, diff, lines, adds, removes });
        self.app.update(cx, |app, cx| app.set_show_files(true, cx));
        cx.emit(ChatEvent::ChangeRecorded);
        cx.notify();
    }

    // ----- sending ---------------------------------------------------------

    /// Sends now, or queues behind the running turn.
    pub fn send(
        &mut self,
        text: String,
        images: Vec<Attachment>,
        context: Option<MessageContext>,
        cx: &mut Context<Self>,
    ) {
        let text = text.trim().to_string();
        if text.is_empty() && images.is_empty() {
            return;
        }
        if self.streaming {
            self.queue.push(Queued { text, images, context });
            cx.notify();
            return;
        }
        self.dispatch(text, images, context, cx);
    }

    fn dispatch(
        &mut self,
        text: String,
        images: Vec<Attachment>,
        context: Option<MessageContext>,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.app.read(cx).session() else {
            self.push_error("No engine session — open a workspace first.".into(), cx);
            return;
        };
        if !text.is_empty() {
            self.history.record(&text);
        }
        let (body, reference_count) = if self.references_dirty && !self.references.is_empty() {
            self.references_dirty = false;
            (references::inject(&self.references, &text), self.references.len())
        } else {
            (text.clone(), 0)
        };
        let payload = match &context {
            Some(context) => format!("{}\n\n{}", context.prompt, body),
            None => body,
        };
        let id = self.next_id();
        let payloads: Vec<ImagePayload> = images.iter().map(|image| image.payload.clone()).collect();
        self.feed.push(FeedItem {
            id,
            kind: FeedKind::User {
                text,
                images,
                reference_count,
                context: context.map(|context| context.label),
            },
        });
        let Some(message) = user_message(&payload, &payloads) else {
            return;
        };
        self.streaming = true;
        self.set_status("Thinking…", cx);
        let sink = self.app.read(cx).sink();
        let _guard = runtime::runtime().enter();
        dispatch(session, message, move |event| {
            sink(event);
        });
        cx.notify();
    }

    fn push_error(&mut self, message: String, cx: &mut Context<Self>) {
        let id = self.next_id();
        self.feed.push(FeedItem { id, kind: FeedKind::Assistant { text: format!("⚠️ {message}") } });
        cx.notify();
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.app.read(cx).session() {
            session.cancel();
        }
        self.handle_idle(cx);
        cx.notify();
    }

    pub fn dequeue(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.queue.len() {
            self.queue.remove(index);
            cx.notify();
        }
    }

    fn drain_queue(&mut self, cx: &mut Context<Self>) {
        if self.queue.is_empty() || self.streaming {
            return;
        }
        let next = self.queue.remove(0);
        self.dispatch(next.text, next.images, next.context, cx);
    }

    pub fn history_up(&mut self, current: &str) -> Option<String> {
        self.history.up(current)
    }

    pub fn history_down(&mut self) -> Option<String> {
        self.history.down()
    }

    // ----- prompts ---------------------------------------------------------

    pub fn respond_permission(&mut self, choice: PromptChoice, cx: &mut Context<Self>) {
        let Some(prompt) = self.permission.take() else { return };
        if let Some(session) = self.app.read(cx).session() {
            session.respond_permission(prompt.id, choice);
        }
        cx.notify();
    }

    pub fn respond_question(&mut self, answer: Option<String>, cx: &mut Context<Self>) {
        let Some(prompt) = self.question.take() else { return };
        if let Some(session) = self.app.read(cx).session() {
            session.respond_ask_user(prompt.id, answer);
        }
        cx.notify();
    }

    // ----- composer helpers --------------------------------------------------

    pub fn set_draft(&mut self, text: String, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::SetDraft(text));
    }

    pub fn append_draft(&mut self, text: String, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::AppendDraft(text));
    }

    pub fn focus_composer(&mut self, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::FocusComposer);
    }

    // ----- attachments -----------------------------------------------------

    pub fn take_attachments(&mut self) -> Vec<Attachment> {
        std::mem::take(&mut self.attachments)
    }

    pub fn remove_attachment(&mut self, id: u64, cx: &mut Context<Self>) {
        self.attachments.retain(|image| image.id != id);
        cx.notify();
    }

    pub fn attach_clipboard_image(&mut self, image: &Image, cx: &mut Context<Self>) -> bool {
        let id = self.next_id();
        match Attachment::from_image(id, image) {
            Some(attachment) => {
                self.attachments.push(attachment);
                cx.notify();
                true
            }
            None => false,
        }
    }

    pub fn pick_images(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn(async move |this, cx| {
            let paths = picked.await.ok().and_then(Result::ok).flatten().unwrap_or_default();
            let images = runtime::blocking(move || {
                Ok(paths.iter().filter_map(|path| read_image(path).ok()).collect::<Vec<_>>())
            })
            .await
            .unwrap_or_default();
            this.update(cx, |chat, cx| {
                for payload in images {
                    let id = chat.next_id();
                    if let Some(attachment) = Attachment::decode(id, payload) {
                        chat.attachments.push(attachment);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // ----- references --------------------------------------------------------

    pub fn pick_references(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Add Reference".into()),
        });
        cx.spawn(async move |this, cx| {
            let paths = picked.await.ok().and_then(Result::ok).flatten().unwrap_or_default();
            let docs = runtime::blocking(move || {
                Ok(paths
                    .iter()
                    .map(|path| {
                        let path = path.to_string_lossy().to_string();
                        let text = read_capped(&path)
                            .map(|text| references::truncate(&text))
                            .unwrap_or_default();
                        let text = if references::looks_binary(&text) { String::new() } else { text };
                        (path, text)
                    })
                    .collect::<Vec<_>>())
            })
            .await
            .unwrap_or_default();
            this.update(cx, |chat, cx| {
                for (path, text) in docs {
                    chat.push_reference(path, text, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Adds a pasted http(s) link as a reference; returns false when `text`
    /// is not a bare link so the paste goes through as text.
    pub fn add_reference_url(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        if !references::is_url(text) {
            return false;
        }
        let url = text.trim().to_string();
        let name = url.split('/').rfind(|part| !part.is_empty()).unwrap_or(&url).to_string();
        self.set_status(format!("Fetching {name}…"), cx);
        cx.spawn(async move |this, cx| {
            let fetched = runtime::run(fetch_reference(url.clone())).await;
            this.update(cx, |chat, cx| match fetched {
                Ok(text) => {
                    chat.push_reference(url, references::truncate(&text), cx);
                    if chat.app.read(cx).status().starts_with("Fetching") {
                        chat.set_status("Ready", cx);
                    }
                }
                Err(_) => chat.set_status("Fetch failed", cx),
            })
            .ok();
        })
        .detach();
        true
    }

    fn push_reference(&mut self, path: String, text: String, cx: &mut Context<Self>) {
        let id = self.next_id();
        let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or(&path).to_string();
        self.references.push(Reference { id, name, path, text });
        self.references_dirty = true;
        cx.notify();
    }

    pub fn remove_reference(&mut self, id: u64, cx: &mut Context<Self>) {
        self.references.retain(|doc| doc.id != id);
        self.references_dirty = true;
        cx.notify();
    }

    // ----- history ---------------------------------------------------------

    pub fn start_new_session(&mut self, cx: &mut Context<Self>) {
        if self.streaming {
            return;
        }
        let Some(session) = self.app.read(cx).session() else { return };
        cx.spawn(async move |this, cx| {
            let _ = runtime::spawn(async move { session.new_session().await }).await;
            this.update(cx, |chat, cx| {
                chat.reset(cx);
                chat.set_status("Ready", cx);
            })
            .ok();
        })
        .detach();
    }

    pub fn open_session(&mut self, id: String, cx: &mut Context<Self>) {
        if self.streaming {
            return;
        }
        let Some(session) = self.app.read(cx).session() else { return };
        cx.spawn(async move |this, cx| {
            let Ok(turns) = runtime::spawn(async move { session.load_session(&id).await }).await
            else {
                return;
            };
            this.update(cx, |chat, cx| {
                chat.reset(cx);
                chat.replay(turns, cx);
                chat.set_status("Loaded session", cx);
            })
            .ok();
        })
        .detach();
    }

    fn replay(&mut self, turns: Vec<Turn>, cx: &mut Context<Self>) {
        for turn in turns {
            let id = self.next_id();
            match turn.role.as_str() {
                "tool" => {
                    let name = turn.tool_name.clone().unwrap_or_default();
                    if HIDDEN_TOOLS.contains(&name.as_str()) {
                        continue;
                    }
                    let input = turn.tool_input.clone().unwrap_or_default();
                    let output = turn.tool_output.clone().unwrap_or_default();
                    let mut tool = ToolCard {
                        tool_id: format!("replay-{id}"),
                        title: title_for(&name, &input).unwrap_or_else(|| name.clone()),
                        name: name.clone(),
                        subtitle: None,
                        detail: output.chars().take(TOOL_DETAIL_CHARS).collect(),
                        running: false,
                        is_error: turn.is_error,
                        badge: None,
                        stat: None,
                    };
                    if name == "message_workspace" {
                        if let Some(target) = input_field(&input, &["target"]) {
                            tool.title = target;
                        }
                        tool.subtitle = input_field(&input, &["task"]);
                    }
                    apply_badge(&mut tool, &output);
                    self.feed.push(FeedItem { id, kind: FeedKind::Tool(tool) });
                    if !turn.is_error && matches!(name.as_str(), "file_write" | "file_edit") {
                        self.record_file_change(&name, &input, cx);
                    }
                }
                role => {
                    let images = turn
                        .images
                        .into_iter()
                        .filter_map(|payload| Attachment::decode(self.next_id + 1_000_000, payload))
                        .collect();
                    let kind = match role {
                        "user" => FeedKind::User {
                            text: turn.text,
                            images,
                            reference_count: 0,
                            context: None,
                        },
                        "thinking" => FeedKind::Thinking { text: turn.text },
                        _ => FeedKind::Assistant { text: turn.text },
                    };
                    self.feed.push(FeedItem { id, kind });
                }
            }
        }
        cx.notify();
    }
}

fn apply_badge(tool: &mut ToolCard, output: &str) {
    match tool.name.as_str() {
        "file_write" => {
            tool.badge = Some('A');
            if let Some(lines) = output.split(' ').find(|word| {
                !word.is_empty() && word.chars().all(|c| c.is_ascii_digit())
            }) {
                tool.stat = Some(format!("+{lines}"));
            }
        }
        "file_edit" => tool.badge = Some('M'),
        _ => {}
    }
}

fn tail(text: &mut String, max_chars: usize) {
    let count = text.chars().count();
    if count > max_chars {
        let cut = text.char_indices().nth(count - max_chars).map(|(at, _)| at).unwrap_or(0);
        text.drain(..cut);
    }
}

fn read_capped(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let capped = &bytes[..bytes.len().min(MAX_FILE_BYTES)];
    Ok(String::from_utf8_lossy(capped).to_string())
}

fn read_image(path: &std::path::Path) -> Result<ImagePayload, String> {
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if !IMAGE_EXTENSIONS.contains(&extension.as_str()) {
        return Err("not an image".into());
    }
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("image is larger than 20 MB".into());
    }
    let media_type = match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "image/png",
    };
    Ok(ImagePayload {
        media_type: media_type.into(),
        data: base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

async fn fetch_reference(url: String) -> Result<String, String> {
    let response = reqwest::get(&url).await.map_err(|error| error.to_string())?;
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    let body = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_FETCH_BYTES)]).to_string();
    Ok(if content_type.contains("html") { references::strip_html(&body) } else { body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_last_characters() {
        let mut text = "abcdef".to_string();
        tail(&mut text, 3);
        assert_eq!(text, "def");
    }

    #[test]
    fn write_badge_reads_line_count() {
        let mut tool = ToolCard {
            tool_id: String::new(),
            name: "file_write".into(),
            title: String::new(),
            subtitle: None,
            detail: String::new(),
            running: false,
            is_error: false,
            badge: None,
            stat: None,
        };
        apply_badge(&mut tool, "Wrote 42 lines to x");
        assert_eq!(tool.badge, Some('A'));
        assert_eq!(tool.stat.as_deref(), Some("+42"));
    }
}
