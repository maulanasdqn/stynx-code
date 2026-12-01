use std::sync::Arc;

use futures::channel::mpsc::UnboundedSender;
use gpui_kit::{Context, EventEmitter, PathPromptOptions, SharedString, Task};
use stynx_code_types::PermissionMode;

use crate::application::bridges::EventSink;
use crate::application::session::{self, Session, current_interns, session_info};
use crate::domain::models::{InternInfo, SessionInfo, SessionSummary};
use crate::domain::ui_event::UiEvent;
use crate::prefs::Prefs;
use crate::runtime;

const MAX_INDEX_ENTRIES: usize = 3000;
const IGNORED_DIRS: [&str; 8] =
    ["node_modules", "target", ".git", "build", "DerivedData", "dist", ".next", "gen"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Chat,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeChoice {
    Normal,
    Auto,
    Plan,
    Bypass,
}

impl ModeChoice {
    pub const ALL: [ModeChoice; 4] = [Self::Normal, Self::Auto, Self::Plan, Self::Bypass];

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Auto => "Auto",
            Self::Plan => "Plan",
            Self::Bypass => "Bypass",
        }
    }

    fn permission_mode(self) -> PermissionMode {
        match self {
            Self::Normal => PermissionMode::Normal,
            Self::Auto => PermissionMode::AutoAccept,
            Self::Plan => PermissionMode::Plan,
            Self::Bypass => PermissionMode::Bypass,
        }
    }
}

pub enum AppEvent {
    /// A session is live; `workspace_changed` means the transcript belongs
    /// to another project and must be cleared.
    SessionStarted { workspace_changed: bool },
}

/// Workspace- and session-level state: which project is open, the engine
/// session for it, and the settings shown in the sidebar.
pub struct AppState {
    session: Option<Arc<Session>>,
    info: Option<SessionInfo>,
    status: SharedString,
    boot_error: Option<String>,
    needs_workspace: bool,
    starting: bool,
    sessions: Vec<SessionSummary>,
    interns: Vec<InternInfo>,
    mode: ModeChoice,
    thinking: bool,
    prefs: Prefs,
    view_mode: ViewMode,
    show_sidebar: bool,
    show_files: bool,
    file_index: Arc<Vec<String>>,
    pending_open: Option<String>,
    events: UnboundedSender<UiEvent>,
    _index_task: Option<Task<()>>,
}

impl EventEmitter<AppEvent> for AppState {}

impl AppState {
    pub fn new(events: UnboundedSender<UiEvent>) -> Self {
        let prefs = Prefs::load();
        let view_mode = if prefs.code_mode { ViewMode::Code } else { ViewMode::Chat };
        Self {
            session: None,
            info: None,
            status: "Starting…".into(),
            boot_error: None,
            needs_workspace: false,
            starting: false,
            sessions: Vec::new(),
            interns: Vec::new(),
            mode: ModeChoice::Normal,
            thinking: true,
            prefs,
            view_mode,
            show_sidebar: view_mode == ViewMode::Chat,
            show_files: true,
            file_index: Arc::new(Vec::new()),
            pending_open: None,
            events,
            _index_task: None,
        }
    }

    pub fn session(&self) -> Option<Arc<Session>> {
        self.session.clone()
    }

    pub fn info(&self) -> Option<&SessionInfo> {
        self.info.as_ref()
    }

    pub fn workspace_path(&self) -> Option<&str> {
        self.info.as_ref().map(|info| info.workspace_path.as_str())
    }

    pub fn status(&self) -> &SharedString {
        &self.status
    }

    pub fn boot_error(&self) -> Option<&str> {
        self.boot_error.as_deref()
    }

    pub fn needs_workspace(&self) -> bool {
        self.needs_workspace
    }

    pub fn sessions(&self) -> &[SessionSummary] {
        &self.sessions
    }

    pub fn interns(&self) -> &[InternInfo] {
        &self.interns
    }

    pub fn mode(&self) -> ModeChoice {
        self.mode
    }

    pub fn thinking(&self) -> bool {
        self.thinking
    }

    pub fn recent_workspaces(&self) -> &[String] {
        &self.prefs.recent_workspaces
    }

    pub fn view_mode(&self) -> ViewMode {
        self.view_mode
    }

    pub fn show_sidebar(&self) -> bool {
        self.show_sidebar
    }

    pub fn show_files(&self) -> bool {
        self.show_files
    }

    pub fn file_index(&self) -> Arc<Vec<String>> {
        self.file_index.clone()
    }

    pub fn sink(&self) -> EventSink {
        let events = self.events.clone();
        Arc::new(move |event| events.unbounded_send(event).is_ok())
    }

    pub fn set_status(&mut self, status: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.status = status.into();
        cx.notify();
    }

    pub fn set_show_sidebar(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_sidebar = show;
        cx.notify();
    }

    pub fn set_show_files(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_files = show;
        cx.notify();
    }

    pub fn set_view_mode(&mut self, mode: ViewMode, cx: &mut Context<Self>) {
        if self.view_mode == mode {
            return;
        }
        self.view_mode = mode;
        if mode == ViewMode::Code {
            self.show_sidebar = false;
        }
        self.prefs.set_code_mode(mode == ViewMode::Code);
        cx.notify();
    }

    /// Switches to Code mode and asks the IDE to open `path` (absolute or
    /// workspace-relative).
    pub fn open_in_editor(&mut self, path: String, cx: &mut Context<Self>) {
        self.pending_open = Some(path);
        self.set_view_mode(ViewMode::Code, cx);
        cx.notify();
    }

    pub fn take_pending_open(&mut self) -> Option<String> {
        self.pending_open.take()
    }

    pub fn toggle_view_mode(&mut self, cx: &mut Context<Self>) {
        let next = match self.view_mode {
            ViewMode::Chat => ViewMode::Code,
            ViewMode::Code => ViewMode::Chat,
        };
        self.set_view_mode(next, cx);
    }

    /// Opens `launch` (a folder passed on the command line), else the most
    /// recent workspace, else asks for a folder; a failed start asks too.
    pub fn boot(&mut self, launch: Option<String>, cx: &mut Context<Self>) {
        match launch.or_else(|| self.prefs.recent_workspaces.first().cloned()) {
            Some(path) => self.open_workspace_then(Some(path), None, true, cx),
            None => self.choose_workspace(cx),
        }
    }

    pub fn choose_workspace(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| {
            let path = picked
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
                .and_then(|paths| paths.into_iter().next());
            this.update(cx, |app, cx| match path {
                Some(path) => {
                    app.open_workspace(Some(path.to_string_lossy().to_string()), None, cx)
                }
                None if app.session.is_none() => {
                    app.needs_workspace = true;
                    app.set_status("No workspace", cx);
                }
                None => {}
            })
            .ok();
        })
        .detach();
    }

    pub fn open_workspace(
        &mut self,
        path: Option<String>,
        provider: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.open_workspace_then(path, provider, false, cx);
    }

    fn open_workspace_then(
        &mut self,
        path: Option<String>,
        provider: Option<String>,
        choose_on_failure: bool,
        cx: &mut Context<Self>,
    ) {
        if self.starting {
            return;
        }
        self.starting = true;
        self.boot_error = None;
        self.set_status("Starting…", cx);
        let sink = self.sink();
        cx.spawn(async move |this, cx| {
            let started = runtime::run(session::start(path, provider, sink)).await;
            this.update(cx, |app, cx| {
                app.starting = false;
                match started {
                    Ok(session) => app.adopt(session, cx),
                    Err(error) => {
                        app.boot_error = Some(error);
                        app.set_status("Init failed", cx);
                        if choose_on_failure {
                            app.choose_workspace(cx);
                        }
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn adopt(&mut self, session: Arc<Session>, cx: &mut Context<Self>) {
        let info = session_info(&session);
        let workspace_changed = self
            .info
            .as_ref()
            .is_some_and(|previous| previous.workspace_path != info.workspace_path);
        if let Some(previous) = self.session.replace(session.clone()) {
            previous.cancel();
        }
        session.set_mode(self.mode.permission_mode());
        session.set_thinking(self.thinking);
        self.interns = info.interns.clone();
        self.prefs.remember_workspace(&info.workspace_path);
        self.rebuild_file_index(info.workspace_path.clone(), cx);
        self.info = Some(info);
        self.needs_workspace = false;
        self.boot_error = None;
        self.set_status("Ready", cx);
        self.refresh_sessions(cx);
        cx.emit(AppEvent::SessionStarted { workspace_changed });
    }

    pub fn switch_provider(&mut self, provider: String, cx: &mut Context<Self>) {
        let path = self.workspace_path().map(str::to_string);
        self.open_workspace(path, Some(provider), cx);
    }

    pub fn forget_workspace(&mut self, path: &str, cx: &mut Context<Self>) {
        self.prefs.forget_workspace(path);
        cx.notify();
    }

    pub fn refresh_sessions(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else { return };
        cx.spawn(async move |this, cx| {
            let Ok(list) = runtime::spawn(async move { session.list_sessions().await }).await
            else {
                return;
            };
            this.update(cx, |app, cx| {
                app.sessions = list;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn delete_session(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else { return };
        cx.spawn(async move |this, cx| {
            let _ = runtime::spawn(async move { session.delete_session(&id).await }).await;
            this.update(cx, |app, cx| app.refresh_sessions(cx)).ok();
        })
        .detach();
    }

    pub fn set_mode(&mut self, mode: ModeChoice, cx: &mut Context<Self>) {
        self.mode = mode;
        if let Some(session) = &self.session {
            session.set_mode(mode.permission_mode());
        }
        cx.notify();
    }

    /// The engine reports mode switches it makes itself (plan approval).
    pub fn mode_changed_by_engine(&mut self, mode: &str, cx: &mut Context<Self>) {
        let mode = match mode {
            "Plan" => ModeChoice::Plan,
            "Bypass" => ModeChoice::Bypass,
            "Auto-accept" => ModeChoice::Auto,
            _ => ModeChoice::Normal,
        };
        self.mode = mode;
        cx.notify();
    }

    pub fn set_thinking(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.thinking = enabled;
        if let Some(session) = &self.session {
            session.set_thinking(enabled);
        }
        cx.notify();
    }

    pub fn set_model(&mut self, model: &str, cx: &mut Context<Self>) {
        let model = model.trim();
        if model.is_empty() {
            return;
        }
        let Some(session) = &self.session else { return };
        let id = session.set_model(model);
        if let Some(info) = &mut self.info {
            info.model_id = id;
        }
        cx.notify();
    }

    pub fn save_intern_key(&mut self, env_name: String, value: String, cx: &mut Context<Self>) {
        let value = value.trim().to_string();
        if value.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let saved = runtime::blocking(move || {
                stynx_code_app::save_provider_key(&env_name, &value)
                    .map_err(|error| error.to_string())?;
                Ok(current_interns())
            })
            .await;
            this.update(cx, |app, cx| match saved {
                Ok(interns) => {
                    app.interns = interns;
                    cx.notify();
                }
                Err(error) => app.set_status(format!("Key not saved: {error}"), cx),
            })
            .ok();
        })
        .detach();
    }

    pub fn refresh_interns(&mut self, cx: &mut Context<Self>) {
        self.interns = current_interns();
        cx.notify();
    }

    fn rebuild_file_index(&mut self, root: String, cx: &mut Context<Self>) {
        self._index_task = Some(cx.spawn(async move |this, cx| {
            let index = runtime::blocking(move || Ok(list_project_files(&root))).await;
            this.update(cx, |app, cx| {
                app.file_index = Arc::new(index.unwrap_or_default());
                cx.notify();
            })
            .ok();
        }));
    }
}

fn list_project_files(root: &str) -> Vec<String> {
    let base = std::path::PathBuf::from(root);
    let mut out = Vec::new();
    walk(&base, &base, &mut out);
    out.sort();
    out
}

fn walk(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if out.len() >= MAX_INDEX_ENTRIES {
            return;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || IGNORED_DIRS.contains(&name.as_str()) {
            continue;
        }
        if path.is_dir() {
            walk(base, &path, out);
        } else if let Ok(relative) = path.strip_prefix(base) {
            out.push(relative.to_string_lossy().to_string());
        }
    }
}

pub fn last_component(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().filter(|name| !name.is_empty()).unwrap_or(path)
}
