mod agent_context;
#[cfg(feature = "dev-screenshot")]
mod dev_summary;
mod diagnostics;
mod disk_sync;
mod document;
mod file_paths;
mod file_tree;
mod panel_visibility;
mod parked;
mod source_control;
mod tabs;
mod workspace_root;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{AnyWindowHandle, Context, Entity, EventEmitter, SharedString, Subscription, Task, Window};
use stynx_remote::git::GitStatus;
use stynx_remote::workspace::FileNode;

use crate::application::workspace_files::WorkspaceFiles;
use crate::state::app_state::{AppEvent, AppState};
use crate::state::chat::{ChatEvent, ChatState};
use crate::state::remote::RemoteState;
use parked::ParkedWorkspace;
use workspace_root::{FilesKey, FilesWatch};

pub use agent_context::{EditorContext, build_context};
pub use diagnostics::{Diagnostic, LspStatus};
pub use document::{Document, Tab, TabContent};
pub use file_paths::{detect_language, extract_name, extract_parent};
pub use panel_visibility::SidePanel;

pub enum IdeEvent {
    RootChanged,
    DocumentOpened { path: String },
    DocumentChanged { path: String },
    DocumentSaved { path: String },
    DocumentClosed { path: String },
    Reveal { path: String, line: u32, column: u32 },
}

pub struct IdeSources {
    pub app: Entity<AppState>,
    pub chat: Entity<ChatState>,
    pub remote: Entity<RemoteState>,
}

pub struct IdeState {
    app: Entity<AppState>,
    remote: Entity<RemoteState>,
    window: AnyWindowHandle,
    files_key: Option<FilesKey>,
    files: Option<WorkspaceFiles>,
    parked: HashMap<FilesKey, ParkedWorkspace>,
    _watch: Option<FilesWatch>,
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
    pub fn new(sources: IdeSources, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = Self::subscribe_sources(&sources, cx);
        let IdeSources { app, remote, .. } = sources;
        let mut this = Self {
            app,
            remote,
            window: window.window_handle(),
            files_key: None,
            files: None,
            parked: HashMap::new(),
            _watch: None,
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

    fn subscribe_sources(sources: &IdeSources, cx: &mut Context<Self>) -> Vec<Subscription> {
        let IdeSources { app, chat, remote } = sources;
        vec![
            cx.observe(remote, |ide, _, cx| ide.attach_current(cx)),
            cx.subscribe(remote, |ide, _, event, cx| ide.apply_remote_event(event, cx)),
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

    pub fn files(&self) -> Option<&WorkspaceFiles> {
        self.files.as_ref()
    }

    pub fn root_path(&self) -> Option<PathBuf> {
        self.files.as_ref().and_then(WorkspaceFiles::local_path).map(Path::to_path_buf)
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
