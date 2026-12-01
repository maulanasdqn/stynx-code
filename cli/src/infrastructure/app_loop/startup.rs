use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crossterm::event::Event;
use stynx_agent::permission::{ConfigAwarePermissionChecker, PromptBridge, PromptRequest};
use stynx_core::Provider;
use stynx_tools::{QuestionBridge, QuestionRequest, SharedQuestionBridge};
use tokio::sync::mpsc;

use crate::tui::TuiApp;
use crate::infrastructure::terminal::set_current_model;

use super::start_key_reader;

pub(super) struct LoopChannels {
    pub(super) key_rx: mpsc::UnboundedReceiver<Event>,
    pub(super) stop: Arc<AtomicBool>,
    pub(super) prompt_rx: mpsc::UnboundedReceiver<PromptRequest>,
    pub(super) question_rx: mpsc::UnboundedReceiver<QuestionRequest>,
}

pub(super) fn open_tui(provider: &Arc<dyn Provider>, cwd: &str) -> Option<TuiApp> {
    let mut tui = match TuiApp::new() {
        Ok(t) => t,
        Err(e) => { eprintln!("TUI init failed: {e}"); return None; }
    };
    tui.state.model_name = provider.model_name();
    tui.state.context_window = provider.context_window();
    tui.state.git_branch = crate::infrastructure::terminal::load_git_branch();
    tui.state.cwd = cwd.to_string();
    Some(tui)
}

pub(super) fn apply_saved_settings(
    tui: &mut TuiApp,
    provider: &Arc<dyn Provider>,
    anthropic: Option<&Arc<stynx_providers::AnthropicProvider>>,
) {
    let persisted = crate::tui::persistence::load();
    crate::tui::persistence::apply_to(&mut tui.state, &persisted);
    set_current_model(&tui.state.model_name);
    if anthropic.is_some() {
        provider.toggle_thinking();
    }
}

pub(super) fn start_input_channels(
    pause_flag: &Arc<AtomicBool>,
    permission: &ConfigAwarePermissionChecker,
    ask_user_bridge_handle: SharedQuestionBridge,
) -> LoopChannels {
    let (key_tx, key_rx) = mpsc::unbounded_channel::<Event>();
    let stop = Arc::new(AtomicBool::new(false));
    start_key_reader(key_tx, stop.clone(), pause_flag.clone());

    let (prompt_bridge, prompt_rx) = PromptBridge::new();
    permission.install_prompt_bridge(prompt_bridge);

    let (question_bridge, question_rx) = QuestionBridge::new();
    ask_user_bridge_handle.set(question_bridge);

    LoopChannels { key_rx, stop, prompt_rx, question_rx }
}
