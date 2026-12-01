mod engine_events;
mod sub_agents;
mod tool_diff;
mod tool_events;
mod tool_summary;
mod transcript;

use super::{ConversationState, InputState, ModalState, ToastState};

pub use sub_agents::SubAgentState;
pub use tool_diff::{build_diff_for, excerpt_lines};
pub use tool_summary::summarize_tool_input;

#[derive(Clone)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub updated_at: u64,
    pub pinned: bool,
}

pub struct SidebarState {
    pub visible: bool,
    pub title: String,
    pub session_id: String,
    pub version: String,
    pub sessions: Vec<SessionSummary>,
}

impl SidebarState {
    pub fn new() -> Self {
        Self {
            visible: true,
            title: "New session".to_string(),
            session_id: String::new(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            sessions: Vec::new(),
        }
    }
}

impl Default for SidebarState {
    fn default() -> Self { Self::new() }
}

pub struct AppState {
    pub input: InputState,
    pub conversation: ConversationState,
    pub modal: ModalState,
    pub sidebar: SidebarState,
    pub toasts: ToastState,
    pub model_name: String,
    pub permission_mode: String,
    pub total_cost: f64,
    pub git_branch: Option<String>,
    pub cwd: String,
    pub is_streaming: bool,
    pub spinner_frame: usize,
    pub spinner_tick: u8,
    pub total_input: u64,
    pub total_output: u64,
    pub last_input_tokens: u64,
    pub context_window: u64,
    pub recent_models: Vec<String>,
    pub tool_details: bool,

    pub live_thinking: String,

    pub sub_agents: Vec<SubAgentState>,

    pub last_summary: Option<Vec<(String, bool)>>,

    pub diff_panel: DiffPanelState,
    pub text_break: bool,

    pub is_pending: bool,
    pub elapsed_secs: u64,
    pub stale_warned: bool,
}

#[derive(Default)]
pub struct DiffPanelState {
    pub scroll: usize,
    pub focused: bool,
}

impl AppState {
    pub fn push_recent_model(&mut self, id: &str) {
        self.recent_models.retain(|m| m != id);
        self.recent_models.insert(0, id.to_string());
        if self.recent_models.len() > 8 {
            self.recent_models.truncate(8);
        }
    }

    pub fn cycle_recent_model(&mut self) -> Option<String> {
        if self.recent_models.len() < 2 {
            return None;
        }
        let next = self.recent_models.remove(1);
        self.recent_models.insert(0, next.clone());
        Some(next)
    }
}

impl AppState {
    pub fn new() -> Self {
        Self {
            input: InputState::new(),
            conversation: ConversationState::new(),
            modal: ModalState::new(),
            sidebar: SidebarState::new(),
            toasts: ToastState::new(),
            model_name: String::from("claude-opus-4-8"),
            permission_mode: String::from("Normal"),
            total_cost: 0.0,
            git_branch: None,
            cwd: std::env::current_dir().ok()
                .and_then(|p| p.to_str().map(|s| s.to_string()))
                .unwrap_or_default(),
            is_streaming: false,
            spinner_frame: 0,
            spinner_tick: 0,
            total_input: 0,
            total_output: 0,
            last_input_tokens: 0,
            context_window: 200_000,
            recent_models: Vec::new(),
            tool_details: true,
            live_thinking: String::new(),
            sub_agents: Vec::new(),
            last_summary: None,
            diff_panel: DiffPanelState::default(),
            text_break: false,
            is_pending: false,
            elapsed_secs: 0,
            stale_warned: false,
        }
    }
}

impl Default for AppState {
    fn default() -> Self { Self::new() }
}
