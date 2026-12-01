mod agent_context;
mod diagnostics;
mod disk_sync;
mod file_paths;
mod file_tree;
mod panel_visibility;
mod source_control;
mod tabs;
mod workspace_root;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::component::diff::DiffState;
use gpui_kit::component::input::EditorState;
use gpui_kit::{
    AnyWindowHandle, Context, Entity, EventEmitter, SharedString, Subscription, Task, Window,
};

use crate::application::workspace::{root::WorkspaceRoot, watch::WorkspaceWatcher};
use crate::domain::ide_fs::FileNode;
use crate::domain::ide_git::GitStatus;
use crate::state::app_state::{AppEvent, AppState};
use crate::state::chat::{ChatEvent, ChatState};

pub use agent_context::{EditorContext, build_context};
pub use diagnostics::{Diagnostic, LspStatus};
pub use file_paths::{detect_language, extract_name, extract_parent};
pub use panel_visibility::SidePanel;

pub struct Document {
    pub editor: Entity<EditorState>,
    pub fingerprint: String,
    pub disk_fingerprint: Option<String>,
    pub version: i64,
    _subscription: Subscription,
}

pub enum TabContent {
    Text(Document),
    Diff(Entity<DiffState>),
    Binary,
    Large,
}

pub struct Tab {
    pub key: String,
    pub path: String,
    pub name: String,
    pub content: TabContent,
    pub dirty: bool,
    pub conflict: bool,
}

impl Tab {
    pub fn document(&self) -> Option<&Document> {
        match &self.content {
            TabContent::Text(document) => Some(document),
            _ => None,
        }
    }
}

pub enum IdeEvent {
    RootChanged,
    DocumentOpened { path: String },
    DocumentChanged { path: String },
    DocumentSaved { path: String },
    DocumentClosed { path: String },
    Reveal { path: String, line: u32, column: u32 },
}

pub struct IdeState {
    app: Entity<AppState>,
    window: AnyWindowHandle,
    root: Option<WorkspaceRoot>,
    _watcher: Option<WorkspaceWatcher>,
    tree: HashMap<String, Vec<FileNode>>,
    expanded: HashSet<String>,
    tabs: Vec<Tab>,
    active: Option<String>,
    side_panel: Option<SidePanel>,
    quick_open: bool,
    file_index: Arc<Vec<String>>,
    message: SharedString,
    git: GitStatus,
    git_busy: bool,
    diagnostics: BTreeMap<String, Vec<Diagnostic>>,
    lsp_status: BTreeMap<String, LspStatus>,
    agent_visible: bool,
    terminal_visible: bool,
    include_context: bool,
    _git_task: Option<Task<()>>,
    _fs_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<IdeEvent> for IdeState {}

impl IdeState {
    pub fn new(
        app: Entity<AppState>,
        chat: Entity<ChatState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = Self::subscribe_sources(&app, &chat, cx);
        let mut this = Self {
            app,
            window: window.window_handle(),
            root: None,
            _watcher: None,
            tree: HashMap::new(),
            expanded: HashSet::from([String::new()]),
            tabs: Vec::new(),
            active: None,
            side_panel: Some(SidePanel::Explorer),
            quick_open: false,
            file_index: Arc::new(Vec::new()),
            message: SharedString::default(),
            git: GitStatus::default(),
            git_busy: false,
            diagnostics: BTreeMap::new(),
            lsp_status: BTreeMap::new(),
            agent_visible: true,
            terminal_visible: false,
            include_context: true,
            _git_task: None,
            _fs_task: None,
            _subscriptions: subscriptions,
        };
        this.attach_current(cx);
        if let Some(path) = this.app.update(cx, |app, _| app.take_pending_open()) {
            this.open_external_path(&path, cx);
        }
        this
    }

    fn subscribe_sources(
        app: &Entity<AppState>,
        chat: &Entity<ChatState>,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.subscribe(app, |ide, _, event, cx| match event {
                AppEvent::SessionStarted { .. } => ide.attach_current(cx),
            }),
            cx.subscribe(chat, |ide, _, event, cx| {
                if let ChatEvent::AgentEdited(path) = event {
                    ide.on_agent_edited(path, cx);
                }
            }),
            cx.observe(app, |ide, app, cx| {
                if let Some(path) = app.update(cx, |app, _| app.take_pending_open()) {
                    ide.open_external_path(&path, cx);
                }
            }),
        ]
    }

    pub fn root(&self) -> Option<&WorkspaceRoot> {
        self.root.as_ref()
    }

    pub fn root_path(&self) -> Option<std::path::PathBuf> {
        self.root.as_ref().map(|root| root.path().to_path_buf())
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active_key(&self) -> Option<&str> {
        self.active.as_deref()
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        let key = self.active.as_deref()?;
        self.tabs.iter().find(|tab| tab.key == key)
    }

    pub fn find_document(&self, path: &str) -> Option<&Document> {
        self.tabs.iter().find(|tab| tab.key == path).and_then(Tab::document)
    }

    pub fn file_index(&self) -> Arc<Vec<String>> {
        self.file_index.clone()
    }

    pub fn message(&self) -> &SharedString {
        &self.message
    }

    pub fn set_message(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.message = message.into();
        cx.notify();
    }
}
