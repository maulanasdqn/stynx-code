mod session_controls;
mod workspace;

use std::sync::Arc;

use futures::channel::mpsc::UnboundedSender;
use gpui_kit::{Context, EventEmitter, SharedString, Task};
use stynx_code_types::PermissionMode;

use crate::application::bridges::EventSink;
use crate::application::session::Session;
use crate::domain::models::{InternSummary, SessionSettings, SessionSummary};
use crate::domain::ui_event::UiEvent;
use crate::prefs::Prefs;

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
    SessionStarted { workspace_changed: bool },
}

pub struct AppState {
    session: Option<Arc<Session>>,
    session_settings: Option<SessionSettings>,
    status: SharedString,
    boot_error: Option<String>,
    needs_workspace: bool,
    starting: bool,
    sessions: Vec<SessionSummary>,
    interns: Vec<InternSummary>,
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
            session_settings: None,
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

    pub fn session_settings(&self) -> Option<&SessionSettings> {
        self.session_settings.as_ref()
    }

    pub fn workspace_path(&self) -> Option<&str> {
        self.session_settings.as_ref().map(|info| info.workspace_path.as_str())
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

    pub fn interns(&self) -> &[InternSummary] {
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
}

pub fn extract_last_component(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().filter(|name| !name.is_empty()).unwrap_or(path)
}
