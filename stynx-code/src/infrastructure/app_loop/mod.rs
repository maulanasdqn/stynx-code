mod display;
mod engine_turn;
mod intern_commands;
mod palette_commands;
mod prompt_bridges;
mod sidebar;
mod slash_handler;
mod ui_actions;

use std::collections::VecDeque;
use std::sync::{Arc, atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering}};
use std::time::{Duration, Instant};

use crossterm::event::Event;
use stynx_code_engine::QueryEngine;
use stynx_code_permission::{ConfigAwarePermissionChecker, PromptBridge, PromptChoice, PromptRequest};
use stynx_code_tools::{QuestionBridge, QuestionRequest, SharedQuestionBridge};

use super::agent_tool::InternTool;
use stynx_code_types::{Conversation, Provider};
use stynx_code_tui::{TuiApp, UiAction};
use tokio::sync::oneshot;
use tokio::sync::mpsc;

use super::app_actions::save_session;
use super::skills::Skill;
use super::terminal::set_current_model;

use sidebar::{refresh_sidebar_sessions, EngineSlot};

struct AppLoop {
    engine: Arc<QueryEngine>,
    session_repo: Arc<dyn stynx_code_memory::SessionRepository>,
    provider: Arc<dyn Provider>,
    anthropic: Option<Arc<stynx_code_provider::AnthropicProvider>>,
    config: stynx_code_config::Settings,
    mode_flag: Arc<AtomicU8>,
    cwd: String,
    system_prompt: String,
    conversation: Conversation,
    skills: Vec<Skill>,
    pause_flag: Arc<AtomicBool>,
    permission: Arc<ConfigAwarePermissionChecker>,
    intern_tools: Vec<Arc<InternTool>>,
    total_input: Arc<AtomicU64>,
    total_output: Arc<AtomicU64>,
    pinned_files: Vec<String>,
    tui: TuiApp,
    key_rx: mpsc::UnboundedReceiver<Event>,
    stop: Arc<AtomicBool>,
    engine_task: EngineSlot,
    engine_started: Option<Instant>,
    last_event_at: Option<Instant>,
    tokens_at_start: (u64, u64),
    prompt_rx: mpsc::UnboundedReceiver<PromptRequest>,
    pending_prompt: Option<oneshot::Sender<PromptChoice>>,
    question_rx: mpsc::UnboundedReceiver<QuestionRequest>,
    pending_question: Option<oneshot::Sender<Option<String>>>,
    queued_prompts: VecDeque<String>,
    deferred: VecDeque<UiAction>,
    early_keys: VecDeque<Event>,
    needs_draw: bool,
    last_signature: u64,
}

#[allow(clippy::too_many_arguments)]
pub async fn run_loop(
    engine: Arc<QueryEngine>,
    _conductor_engine: Arc<QueryEngine>,
    _reflect_engine: Arc<QueryEngine>,
    session_repo: Arc<dyn stynx_code_memory::SessionRepository>,
    provider: Arc<dyn Provider>,
    anthropic: Option<Arc<stynx_code_provider::AnthropicProvider>>,
    config: stynx_code_config::Settings,
    mode_flag: Arc<AtomicU8>,
    cwd: String,
    system_prompt: String,
    conversation: Conversation,
    skills: Vec<Skill>,
    pause_flag: Arc<AtomicBool>,
    permission: Arc<ConfigAwarePermissionChecker>,
    intern_tools: Vec<Arc<InternTool>>,
    ask_user_bridge_handle: SharedQuestionBridge,
) {
    let total_input = Arc::new(AtomicU64::new(0));
    let total_output = Arc::new(AtomicU64::new(0));
    let pinned_files: Vec<String> = Vec::new();
    let model_id = provider.model_name();

    let mut tui = match TuiApp::new() {
        Ok(t) => t,
        Err(e) => { eprintln!("TUI init failed: {e}"); return; }
    };
    tui.state.model_name = model_id.clone();
    tui.state.context_window = provider.context_window();
    tui.state.git_branch = super::terminal::load_git_branch();
    tui.state.cwd = cwd.clone();
    tui.state.restore_conversation(&conversation);
    refresh_sidebar_sessions(&session_repo, &mut tui).await;
    let persisted = stynx_code_tui::persistence::load();
    stynx_code_tui::persistence::apply_to(&mut tui.state, &persisted);
    set_current_model(&model_id);
    if anthropic.is_some() {
        provider.toggle_thinking();
    }

    let (key_tx, key_rx) = mpsc::unbounded_channel::<Event>();
    let stop = Arc::new(AtomicBool::new(false));
    start_key_reader(key_tx, stop.clone(), pause_flag.clone());

    let (prompt_bridge, prompt_rx) = PromptBridge::new();
    permission.install_prompt_bridge(prompt_bridge);

    let (question_bridge, question_rx) = QuestionBridge::new();
    ask_user_bridge_handle.set(question_bridge);

    let mut app = AppLoop {
        engine, session_repo, provider, anthropic, config, mode_flag, cwd, system_prompt,
        conversation, skills, pause_flag, permission, intern_tools,
        total_input, total_output, pinned_files, tui, key_rx, stop,
        engine_task: None,
        engine_started: None,
        last_event_at: None,
        tokens_at_start: (0, 0),
        prompt_rx,
        pending_prompt: None,
        question_rx,
        pending_question: None,
        queued_prompts: VecDeque::new(),
        deferred: VecDeque::new(),
        early_keys: VecDeque::new(),
        needs_draw: true,
        last_signature: 0u64,
    };
    app.run().await;
    app.save_on_exit().await;
}

fn start_key_reader(key_tx: mpsc::UnboundedSender<Event>, stop: Arc<AtomicBool>, pause_for_keys: Arc<AtomicBool>) {
    tokio::task::spawn_blocking(move || {
        while !stop.load(Ordering::Relaxed) {
            if pause_for_keys.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            if crossterm::event::poll(Duration::from_millis(30)).unwrap_or(false) {
                if let Ok(ev) = crossterm::event::read() { if key_tx.send(ev).is_err() { break; } }
            }
        }
    });
}

impl AppLoop {
    async fn run(&mut self) {
        loop {
            let was_in_alt = self.tui.is_in_alt();
            self.tui.sync_pause(&self.pause_flag);
            if self.tui.is_in_alt() && !was_in_alt { self.needs_draw = true; }

            self.update_engine_task().await;
            self.read_bridge_requests();

            self.tui.tick_spinner();

            self.run_pending_actions().await;

            if self.stop.load(Ordering::Relaxed) { break; }

            let signature = self.tui.frame_signature();
            if self.tui.is_in_alt() && (self.needs_draw || signature != self.last_signature) {
                self.tui.draw().ok();
                self.last_signature = signature;
                self.needs_draw = false;
            }

            self.wait_for_key().await;
        }
    }

    async fn wait_for_key(&mut self) {
        tokio::select! {
            key = self.key_rx.recv() => {
                if let Some(key) = key {
                    self.early_keys.push_back(key);
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(16)) => {}
        }
    }

    async fn save_on_exit(&self) {
        save_session(&self.session_repo, &self.conversation).await;
        let sid = self.session_repo.current().await.ok().flatten();
        stynx_code_truncus::capture(sid.as_deref(), &self.cwd, &self.conversation, true).await;
        stynx_code_tui::persistence::save(&stynx_code_tui::persistence::build_snapshot(&self.tui.state));
    }
}
