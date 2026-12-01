use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use gpui_kit::component::diff::{DiffFile, DiffState};
use gpui_kit::component::input::{EditorState, InputEvent};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, AsyncApp, Context, Entity, EventEmitter, SharedString,
    Subscription, Task, WeakEntity, Window,
};

use crate::application::git;
use crate::application::workspace::{fs_ops, index, root::WorkspaceRoot, watch::WorkspaceWatcher};
use crate::domain::ide_fs::FileNode;
use crate::domain::ide_git::GitStatus;
use crate::runtime;
use crate::state::app_state::{AppEvent, AppState};
use crate::state::chat::{ChatEvent, ChatState, MessageContext};

const MAX_SELECTION: usize = 12_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidePanel {
    Explorer,
    Search,
    Git,
    Problems,
    Interns,
    Extensions,
}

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
    /// `path` for files, `diff:<staged>:<path>` for git diffs.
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

#[derive(Clone, Debug)]
pub struct LspStatus {
    pub state: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub severity: u8,
    pub message: String,
    pub source: Option<String>,
    pub line: u32,
    pub column: u32,
}

/// The editor selection or caret the agent panel sends along as context.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorContext {
    pub path: String,
    pub text: String,
    pub start_line: u32,
    pub end_line: u32,
    pub line: u32,
}

pub enum IdeEvent {
    RootChanged,
    DocumentOpened { path: String },
    DocumentChanged { path: String },
    DocumentSaved { path: String },
    DocumentClosed { path: String },
    Reveal { path: String, line: u32, column: u32 },
}

/// Code-mode workspace model: the file tree, open documents, git status and
/// the language-server state that the IDE panels render.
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
        let subscriptions = vec![
            cx.subscribe(&app, |ide, _, event, cx| match event {
                AppEvent::SessionStarted { .. } => ide.attach_current(cx),
            }),
            cx.subscribe(&chat, |ide, _, event, cx| {
                if let ChatEvent::AgentEdited(path) = event {
                    ide.agent_edited(path, cx);
                }
            }),
            cx.observe(&app, |ide, app, cx| {
                if let Some(path) = app.update(cx, |app, _| app.take_pending_open()) {
                    ide.open_external_path(&path, cx);
                }
            }),
        ];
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

    // ----- accessors ---------------------------------------------------------

    pub fn root(&self) -> Option<&WorkspaceRoot> {
        self.root.as_ref()
    }

    pub fn root_path(&self) -> Option<std::path::PathBuf> {
        self.root.as_ref().map(|root| root.path().to_path_buf())
    }

    pub fn children(&self, dir: &str) -> Option<&[FileNode]> {
        self.tree.get(dir).map(Vec::as_slice)
    }

    pub fn is_expanded(&self, dir: &str) -> bool {
        self.expanded.contains(dir)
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

    pub fn document(&self, path: &str) -> Option<&Document> {
        self.tabs.iter().find(|tab| tab.key == path).and_then(Tab::document)
    }

    pub fn side_panel(&self) -> Option<SidePanel> {
        self.side_panel
    }

    pub fn quick_open_visible(&self) -> bool {
        self.quick_open
    }

    pub fn file_index(&self) -> Arc<Vec<String>> {
        self.file_index.clone()
    }

    pub fn message(&self) -> &SharedString {
        &self.message
    }

    pub fn git(&self) -> &GitStatus {
        &self.git
    }

    pub fn git_busy(&self) -> bool {
        self.git_busy
    }

    pub fn diagnostics(&self) -> &BTreeMap<String, Vec<Diagnostic>> {
        &self.diagnostics
    }

    pub fn lsp_status(&self) -> &BTreeMap<String, LspStatus> {
        &self.lsp_status
    }

    pub fn agent_visible(&self) -> bool {
        self.agent_visible
    }

    pub fn terminal_visible(&self) -> bool {
        self.terminal_visible
    }

    pub fn include_context(&self) -> bool {
        self.include_context
    }

    pub fn error_count(&self) -> usize {
        self.diagnostics.values().flatten().filter(|d| d.severity <= 1).count()
    }

    pub fn warning_count(&self) -> usize {
        self.diagnostics.values().flatten().filter(|d| d.severity == 2).count()
    }

    pub fn git_change_count(&self) -> usize {
        self.git.staged.len() + self.git.unstaged.len() + self.git.conflicted.len()
    }

    // ----- simple setters ------------------------------------------------------

    pub fn set_message(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.message = message.into();
        cx.notify();
    }

    pub fn toggle_side_panel(&mut self, panel: SidePanel, cx: &mut Context<Self>) {
        self.side_panel = if self.side_panel == Some(panel) { None } else { Some(panel) };
        if panel == SidePanel::Git {
            self.refresh_git(cx);
        }
        cx.notify();
    }

    pub fn show_side_panel(&mut self, panel: SidePanel, cx: &mut Context<Self>) {
        self.side_panel = Some(panel);
        cx.notify();
    }

    pub fn set_quick_open(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.quick_open = visible;
        if visible {
            self.ensure_index(cx);
        }
        cx.notify();
    }

    pub fn set_agent_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.agent_visible = visible;
        cx.notify();
    }

    pub fn set_terminal_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.terminal_visible = visible;
        cx.notify();
    }

    pub fn set_include_context(&mut self, include: bool, cx: &mut Context<Self>) {
        self.include_context = include;
        cx.notify();
    }

    pub fn set_active(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.tabs.iter().any(|tab| tab.key == key) {
            self.active = Some(key.to_string());
            cx.notify();
        }
    }

    pub fn set_diagnostics(&mut self, path: String, diagnostics: Vec<Diagnostic>, cx: &mut Context<Self>) {
        if diagnostics.is_empty() {
            self.diagnostics.remove(&path);
        } else {
            self.diagnostics.insert(path, diagnostics);
        }
        cx.notify();
    }

    pub fn set_lsp_status(&mut self, server: String, status: LspStatus, cx: &mut Context<Self>) {
        if status.state == "stopped" {
            self.lsp_status.remove(&server);
        } else {
            self.lsp_status.insert(server, status);
        }
        cx.notify();
    }

    // ----- workspace -----------------------------------------------------------

    fn attach_current(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.app.read(cx).workspace_path().map(str::to_string) else { return };
        if self.root.as_ref().is_some_and(|root| root.path().to_string_lossy() == path) {
            return;
        }
        let root = match WorkspaceRoot::new(&path) {
            Ok(root) => root,
            Err(error) => {
                self.set_message(error, cx);
                return;
            }
        };
        let paths = self.tabs.iter().filter(|tab| tab.document().is_some()).map(|tab| tab.path.clone()).collect::<Vec<_>>();
        for path in paths {
            cx.emit(IdeEvent::DocumentClosed { path });
        }
        self.tabs.clear();
        self.active = None;
        self.tree.clear();
        self.expanded = HashSet::from([String::new()]);
        self.file_index = Arc::new(Vec::new());
        self.diagnostics.clear();
        self.message = SharedString::default();
        self.start_watcher(&root, cx);
        self.root = Some(root);
        cx.emit(IdeEvent::RootChanged);
        self.load_dir(String::new(), cx);
        self.refresh_git(cx);
        cx.notify();
    }

    fn start_watcher(&mut self, root: &WorkspaceRoot, cx: &mut Context<Self>) {
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<Vec<String>>();
        self._watcher = match WorkspaceWatcher::start(root.clone(), move |paths| {
            let _ = tx.unbounded_send(paths);
        }) {
            Ok(watcher) => Some(watcher),
            Err(error) => {
                self.message = format!("File watching is off: {error}").into();
                None
            }
        };
        self._fs_task = Some(cx.spawn(async move |this, cx| {
            while let Some(paths) = rx.next().await {
                if this.update(cx, |ide, cx| ide.files_changed(paths, cx)).is_err() {
                    break;
                }
            }
        }));
    }

    fn files_changed(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
        self.refresh_dirs(&paths, cx);
        for path in &paths {
            self.reload_from_disk(path, cx);
        }
        self.refresh_git(cx);
    }

    fn agent_edited(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(relative) = self.relative(path) else { return };
        self.files_changed(vec![relative], cx);
    }

    /// Workspace-relative path for an absolute or relative `path`.
    pub fn relative(&self, path: &str) -> Option<String> {
        let root = self.root.as_ref()?;
        if !path.starts_with('/') {
            return Some(path.to_string());
        }
        root.relative(std::path::Path::new(path))
            .or_else(|| {
                let canonical = std::fs::canonicalize(path).ok()?;
                root.relative(&canonical)
            })
            .filter(|relative| !relative.starts_with(".."))
    }

    fn open_external_path(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(relative) = self.relative(path) else { return };
        let window = self.window;
        cx.spawn(async move |this, cx| {
            // Opened on the next turn so the IDE window is laid out first.
            cx.background_executor().timer(Duration::from_millis(30)).await;
            open_in_window(this, window, relative, None, cx);
        })
        .detach();
    }

    pub fn load_dir(&mut self, dir: String, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        cx.spawn(async move |this, cx| {
            let listing = {
                let dir = dir.clone();
                runtime::blocking(move || fs_ops::list_dir(&root, &dir)).await
            };
            this.update(cx, |ide, cx| match listing {
                Ok(nodes) => {
                    ide.tree.insert(dir, nodes);
                    cx.notify();
                }
                Err(error) => ide.set_message(error, cx),
            })
            .ok();
        })
        .detach();
    }

    pub fn toggle_dir(&mut self, dir: &str, cx: &mut Context<Self>) {
        if !self.expanded.remove(dir) {
            self.expanded.insert(dir.to_string());
            if !self.tree.contains_key(dir) {
                self.load_dir(dir.to_string(), cx);
            }
        }
        cx.notify();
    }

    pub fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.expanded = HashSet::from([String::new()]);
        cx.notify();
    }

    pub fn refresh_dirs(&mut self, paths: &[String], cx: &mut Context<Self>) {
        let dirs: HashSet<String> = paths.iter().map(|path| parent_of(path).to_string()).collect();
        for dir in dirs {
            if self.tree.contains_key(&dir) {
                self.load_dir(dir, cx);
            }
        }
        self.file_index = Arc::new(Vec::new());
    }

    pub fn ensure_index(&mut self, cx: &mut Context<Self>) {
        if !self.file_index.is_empty() {
            return;
        }
        let Some(root) = self.root.clone() else { return };
        cx.spawn(async move |this, cx| {
            let files = runtime::blocking(move || Ok(index::index_files(&root))).await.unwrap_or_default();
            this.update(cx, |ide, cx| {
                ide.file_index = Arc::new(files);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn create_entry(&mut self, path: String, is_dir: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        let dir = parent_of(&path).to_string();
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let created = {
                let path = path.clone();
                runtime::blocking(move || fs_ops::create(&root, &path, is_dir)).await
            };
            let ok = this
                .update(cx, |ide, cx| match created {
                    Ok(()) => {
                        ide.refresh_dirs(std::slice::from_ref(&path), cx);
                        if !dir.is_empty() && !ide.expanded.contains(&dir) {
                            ide.toggle_dir(&dir, cx);
                        }
                        true
                    }
                    Err(error) => {
                        ide.set_message(error, cx);
                        false
                    }
                })
                .unwrap_or(false);
            if ok && !is_dir {
                open_in_window(this, window_handle, path, None, cx);
            }
        })
        .detach();
    }

    pub fn rename_entry(&mut self, from: String, to: String, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        cx.spawn(async move |this, cx| {
            let renamed = {
                let (from, to) = (from.clone(), to.clone());
                runtime::blocking(move || fs_ops::rename(&root, &from, &to)).await
            };
            this.update(cx, |ide, cx| match renamed {
                Ok(()) => {
                    ide.refresh_dirs(&[from.clone(), to.clone()], cx);
                    ide.retarget_tab(&from, &to, cx);
                }
                Err(error) => ide.set_message(error, cx),
            })
            .ok();
        })
        .detach();
    }

    pub fn delete_entry(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        cx.spawn(async move |this, cx| {
            let deleted = {
                let path = path.clone();
                runtime::blocking(move || fs_ops::delete(&root, &path)).await
            };
            this.update(cx, |ide, cx| match deleted {
                Ok(()) => {
                    ide.refresh_dirs(std::slice::from_ref(&path), cx);
                    let prefix = format!("{path}/");
                    let closing: Vec<String> = ide
                        .tabs
                        .iter()
                        .filter(|tab| tab.path == path || tab.path.starts_with(&prefix))
                        .map(|tab| tab.key.clone())
                        .collect();
                    for key in closing {
                        ide.remove_tab(&key, cx);
                    }
                }
                Err(error) => ide.set_message(error, cx),
            })
            .ok();
        })
        .detach();
    }

    fn retarget_tab(&mut self, from: &str, to: &str, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == from) else { return };
        tab.key = to.to_string();
        tab.path = to.to_string();
        tab.name = name_of(to).to_string();
        if let TabContent::Text(document) = &tab.content {
            let language = language_for(to);
            document.editor.update(cx, |editor, cx| editor.set_highlighter(language, cx));
            cx.emit(IdeEvent::DocumentClosed { path: from.to_string() });
            cx.emit(IdeEvent::DocumentOpened { path: to.to_string() });
        }
        if self.active.as_deref() == Some(from) {
            self.active = Some(to.to_string());
        }
        cx.notify();
    }

    // ----- documents -----------------------------------------------------------

    /// Opens `path` (workspace-relative) in a tab, or focuses its tab.
    pub fn open_file(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_file_at(path, None, window, cx);
    }

    pub fn open_file_at(
        &mut self,
        path: String,
        reveal: Option<(u32, u32)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tabs.iter().any(|tab| tab.key == path) {
            self.active = Some(path.clone());
            if let Some((line, column)) = reveal {
                cx.emit(IdeEvent::Reveal { path, line, column });
            }
            cx.notify();
            return;
        }
        let Some(root) = self.root.clone() else { return };
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let read = {
                let path = path.clone();
                runtime::blocking(move || fs_ops::read(&root, &path)).await
            };
            let _ = window_handle.update(cx, |_, window, cx| {
                this.update(cx, |ide, cx| match read {
                    Ok(file) => {
                        ide.insert_tab(path.clone(), file, window, cx);
                        if let Some((line, column)) = reveal {
                            cx.emit(IdeEvent::Reveal { path, line, column });
                        }
                    }
                    Err(error) => ide.set_message(error, cx),
                })
            });
        })
        .detach();
    }

    fn insert_tab(
        &mut self,
        path: String,
        file: crate::domain::ide_fs::FileContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tabs.iter().any(|tab| tab.key == path) {
            self.active = Some(path);
            cx.notify();
            return;
        }
        let content = if file.too_large {
            TabContent::Large
        } else if file.binary || file.content.is_none() {
            TabContent::Binary
        } else {
            let text = file.content.unwrap_or_default();
            let language = language_for(&path);
            let editor = cx.new(|cx| {
                let mut editor = EditorState::new(window, cx).language(language);
                editor.set_value(text, window, cx);
                editor
            });
            let subscription = {
                let path = path.clone();
                cx.subscribe(&editor, move |ide, _, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        ide.document_changed(&path, cx);
                    }
                })
            };
            TabContent::Text(Document {
                editor,
                fingerprint: file.fingerprint,
                disk_fingerprint: None,
                version: 1,
                _subscription: subscription,
            })
        };
        let is_text = matches!(content, TabContent::Text(_));
        self.tabs.push(Tab {
            key: path.clone(),
            name: name_of(&path).to_string(),
            path: path.clone(),
            content,
            dirty: false,
            conflict: false,
        });
        self.active = Some(path.clone());
        if is_text {
            cx.emit(IdeEvent::DocumentOpened { path });
        }
        cx.notify();
    }

    fn document_changed(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) else { return };
        if let TabContent::Text(document) = &mut tab.content {
            document.version += 1;
        }
        if !tab.dirty {
            tab.dirty = true;
            cx.notify();
        }
        cx.emit(IdeEvent::DocumentChanged { path: path.to_string() });
    }

    pub fn save_active(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.active_tab().filter(|tab| tab.document().is_some()).map(|tab| tab.path.clone()) {
            self.save(path, cx);
        }
    }

    pub fn save(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        let Some(document) = self.document(&path) else { return };
        let content = document.editor.read(cx).value().to_string();
        let expected = document.fingerprint.clone();
        cx.spawn(async move |this, cx| {
            let saved = {
                let path = path.clone();
                runtime::blocking(move || fs_ops::save(&root, &path, &content, &expected)).await
            };
            this.update(cx, |ide, cx| match saved {
                Ok(result) if result.conflict => {
                    if let Some(tab) = ide.tabs.iter_mut().find(|tab| tab.key == path) {
                        tab.conflict = true;
                        if let TabContent::Text(document) = &mut tab.content {
                            document.disk_fingerprint = Some(result.fingerprint);
                        }
                    }
                    cx.notify();
                }
                Ok(result) => {
                    ide.mark_saved(&path, result.fingerprint);
                    ide.set_message(format!("Saved {}", name_of(&path)), cx);
                    cx.emit(IdeEvent::DocumentSaved { path: path.clone() });
                    ide.refresh_git(cx);
                }
                Err(error) => ide.set_message(error, cx),
            })
            .ok();
        })
        .detach();
    }

    fn mark_saved(&mut self, path: &str, fingerprint: String) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) {
            tab.dirty = false;
            tab.conflict = false;
            if let TabContent::Text(document) = &mut tab.content {
                document.fingerprint = fingerprint;
                document.disk_fingerprint = None;
            }
        }
    }

    /// Picks up a change on disk: clean documents reload, dirty ones show the
    /// conflict banner.
    pub fn reload_from_disk(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(document) = self.document(path) else { return };
        let Some(root) = self.root.clone() else { return };
        let known = document.fingerprint.clone();
        let path = path.to_string();
        let window = self.window;
        cx.spawn(async move |this, cx| {
            let read = {
                let path = path.clone();
                runtime::blocking(move || fs_ops::read(&root, &path)).await
            };
            let _ = window.update(cx, |_, window, cx| {
                this.update(cx, |ide, cx| ide.apply_disk_read(&path, read, &known, window, cx))
            });
        })
        .detach();
    }

    fn apply_disk_read(
        &mut self,
        path: &str,
        read: Result<crate::domain::ide_fs::FileContent, String>,
        known: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) else { return };
        let dirty = tab.dirty;
        let TabContent::Text(document) = &mut tab.content else { return };
        let file = match read {
            Ok(file) => file,
            Err(_) => {
                tab.conflict = true;
                cx.notify();
                return;
            }
        };
        if file.fingerprint == known {
            return;
        }
        let Some(content) = file.content else { return };
        if dirty {
            document.disk_fingerprint = Some(file.fingerprint);
            tab.conflict = true;
            cx.notify();
            return;
        }
        let editor = document.editor.clone();
        document.fingerprint = file.fingerprint;
        editor.update(cx, |editor, cx| editor.replace_all(content, window, cx));
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) {
            tab.dirty = false;
            tab.conflict = false;
        }
        cx.notify();
    }

    /// `keep_mine` overwrites the disk copy; otherwise the disk copy replaces
    /// the editor contents.
    pub fn resolve_conflict(&mut self, path: String, keep_mine: bool, cx: &mut Context<Self>) {
        if keep_mine {
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) {
                tab.conflict = false;
                if let TabContent::Text(document) = &mut tab.content
                    && let Some(disk) = document.disk_fingerprint.take()
                {
                    document.fingerprint = disk;
                }
            }
            self.save(path, cx);
            return;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) {
            tab.dirty = false;
            if let TabContent::Text(document) = &mut tab.content {
                document.fingerprint = String::new();
            }
        }
        self.reload_from_disk(&path, cx);
    }

    /// Closes a tab; returns false when it has unsaved changes and the caller
    /// should confirm first (then call [`Self::remove_tab`]).
    pub fn close_tab(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        if self.tabs.iter().any(|tab| tab.key == key && tab.dirty) {
            return false;
        }
        self.remove_tab(key, cx);
        true
    }

    pub fn remove_tab(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(index) = self.tabs.iter().position(|tab| tab.key == key) else { return };
        let tab = self.tabs.remove(index);
        if tab.document().is_some() {
            cx.emit(IdeEvent::DocumentClosed { path: tab.path.clone() });
        }
        if self.active.as_deref() == Some(key) {
            self.active = self
                .tabs
                .get(index.min(self.tabs.len().saturating_sub(1)))
                .map(|tab| tab.key.clone());
        }
        cx.notify();
    }

    // ----- git -------------------------------------------------------------------

    pub fn refresh_git(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_path() else { return };
        self._git_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let status = runtime::blocking(move || git::status::status(&root)).await;
            this.update(cx, |ide, cx| {
                match status {
                    Ok(status) => ide.git = status,
                    Err(error) => ide.message = error.into(),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    pub fn git_action(
        &mut self,
        action: impl FnOnce(&std::path::Path) -> Result<(), String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_path() else { return };
        self.git_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::blocking(move || action(&root)).await;
            this.update(cx, |ide, cx| {
                ide.git_busy = false;
                if let Err(error) = result {
                    ide.message = error.into();
                }
                ide.refresh_git(cx);
                for path in ide.tabs.iter().filter(|tab| tab.document().is_some()).map(|tab| tab.path.clone()).collect::<Vec<_>>() {
                    ide.reload_from_disk(&path, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Opens a side-by-side diff tab for a changed file.
    pub fn open_diff(&mut self, path: String, staged: bool, cx: &mut Context<Self>) {
        let Some(root) = self.root_path() else { return };
        let key = format!("diff:{staged}:{path}");
        if self.tabs.iter().any(|tab| tab.key == key) {
            self.tabs.retain(|tab| tab.key != key);
        }
        cx.spawn(async move |this, cx| {
            let diff = {
                let path = path.clone();
                runtime::blocking(move || git::diff::diff(&root, &path, staged)).await
            };
            this.update(cx, |ide, cx| {
                let diff = match diff {
                    Ok(diff) => diff,
                    Err(error) => return ide.set_message(error, cx),
                };
                let content = if diff.too_large {
                    TabContent::Large
                } else if diff.binary {
                    TabContent::Binary
                } else {
                    let patch = unified_patch(&path, &diff.original, &diff.modified);
                    let files = DiffFile::parse(&patch)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|file| file.with_language(language_for(&path)))
                        .collect::<Vec<_>>();
                    let state = cx.new(|cx| {
                        DiffState::new(files, cx).with_mode(gpui_kit::component::diff::DiffMode::Split)
                    });
                    TabContent::Diff(state)
                };
                ide.tabs.push(Tab {
                    key: key.clone(),
                    name: format!("{} ({})", name_of(&path), if staged { "Index" } else { "Working Tree" }),
                    path,
                    content,
                    dirty: false,
                    conflict: false,
                });
                ide.active = Some(key);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // ----- agent context ------------------------------------------------------------

    pub fn editor_context(&self, cx: &gpui_kit::App) -> Option<EditorContext> {
        let tab = self.active_tab()?;
        let document = tab.document()?;
        let editor = document.editor.read(cx);
        let range = editor.selected_range();
        let text = editor.text();
        let start = gpui_kit::component::input::RopeExt::offset_to_position(text, range.start);
        let end = gpui_kit::component::input::RopeExt::offset_to_position(text, range.end);
        let selected = if range.is_empty() { String::new() } else { editor.selected_value().to_string() };
        Some(EditorContext {
            path: tab.path.clone(),
            text: selected,
            start_line: start.line + 1,
            end_line: end.line + 1,
            line: editor.cursor_position().line + 1,
        })
    }

    pub fn agent_context(&self, cx: &gpui_kit::App) -> Option<MessageContext> {
        if !self.include_context {
            return None;
        }
        self.editor_context(cx).map(|context| build_context(&context))
    }
}

/// Opens `path` in the IDE from an async context that has no window.
fn open_in_window(
    this: WeakEntity<IdeState>,
    window: AnyWindowHandle,
    path: String,
    reveal: Option<(u32, u32)>,
    cx: &mut AsyncApp,
) {
    let _ = window.update(cx, |_, window, cx| {
        this.update(cx, |ide, cx| ide.open_file_at(path, reveal, window, cx))
    });
}

pub fn build_context(context: &EditorContext) -> MessageContext {
    let name = name_of(&context.path);
    let has_selection = !context.text.trim().is_empty();
    let label = if has_selection {
        if context.start_line == context.end_line {
            format!("{name} · L{}", context.start_line)
        } else {
            format!("{name} · L{}–{}", context.start_line, context.end_line)
        }
    } else {
        name.to_string()
    };
    let mut prompt = format!("[Context: the user is working in `{}`", context.path);
    if has_selection {
        let fence = language_for(&context.path);
        let fence = if fence == "text" { "" } else { fence };
        let code = if context.text.chars().count() > MAX_SELECTION {
            format!("{}\n…(truncated)", context.text.chars().take(MAX_SELECTION).collect::<String>())
        } else {
            context.text.clone()
        };
        prompt.push_str(&format!(
            " and selected lines {}–{}:]\n```{fence}\n{code}\n```",
            context.start_line, context.end_line
        ));
    } else {
        prompt.push_str(&format!(", cursor at line {}.]", context.line));
    }
    MessageContext { label, prompt }
}

pub fn parent_of(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..at])
}

pub fn name_of(path: &str) -> &str {
    path.rfind('/').map_or(path, |at| &path[at + 1..])
}

fn unified_patch(path: &str, original: &str, modified: &str) -> String {
    let body = similar::TextDiff::from_lines(original, modified)
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{path}"), &format!("b/{path}"))
        .to_string();
    format!("diff --git a/{path} b/{path}\n{body}")
}

/// The tree-sitter grammar name gpui-component highlights `path` with.
pub fn language_for(path: &str) -> &'static str {
    let name = name_of(path).to_ascii_lowercase();
    match name.as_str() {
        "makefile" | "gnumakefile" => return "make",
        "cmakelists.txt" => return "cmake",
        "dockerfile" => return "bash",
        _ => {}
    }
    let extension = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    match extension {
        "rs" => "rust",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "json" | "jsonc" | "json5" => "json",
        "md" | "mdx" | "markdown" => "markdown",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "py" | "pyi" => "python",
        "rb" => "ruby",
        "go" => "go",
        "c" | "h" => "c",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => "cpp",
        "cs" => "csharp",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "swift" => "swift",
        "sh" | "bash" | "zsh" | "fish" => "bash",
        "html" | "htm" => "html",
        "css" | "scss" | "less" => "css",
        "sql" => "sql",
        "lua" => "lua",
        "ex" | "exs" => "elixir",
        "php" => "php",
        "proto" => "proto",
        "scala" | "sc" => "scala",
        "zig" => "zig",
        "svelte" => "svelte",
        "astro" => "astro",
        "graphql" | "gql" => "graphql",
        "erb" => "erb",
        "ejs" => "ejs",
        "diff" | "patch" => "diff",
        "cmake" => "cmake",
        _ => "text",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_follow_extensions() {
        assert_eq!(language_for("src/main.rs"), "rust");
        assert_eq!(language_for("web/App.TSX"), "tsx");
        assert_eq!(language_for("Makefile"), "make");
        assert_eq!(language_for("notes"), "text");
    }

    #[test]
    fn context_describes_selection_or_caret() {
        let caret = EditorContext { path: "src/a.rs".into(), text: String::new(), start_line: 3, end_line: 3, line: 3 };
        let built = build_context(&caret);
        assert_eq!(built.label, "a.rs");
        assert!(built.prompt.ends_with("cursor at line 3.]"));

        let selection = EditorContext { text: "fn x() {}".into(), end_line: 5, ..caret };
        let built = build_context(&selection);
        assert_eq!(built.label, "a.rs · L3–5");
        assert!(built.prompt.contains("```rust\nfn x() {}\n```"));
    }

    #[test]
    fn patch_has_git_header() {
        let patch = unified_patch("a.txt", "one\ntwo\n", "one\nthree\n");
        assert!(patch.starts_with("diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n"));
        assert!(patch.contains("-two\n+three\n"));
    }

    #[test]
    fn paths_split_into_parent_and_name() {
        assert_eq!(parent_of("a/b/c.rs"), "a/b");
        assert_eq!(parent_of("c.rs"), "");
        assert_eq!(name_of("a/b/c.rs"), "c.rs");
    }
}
