mod display;
mod engine_turn;
mod intern_commands;
mod palette_commands;
mod prompt_bridges;
mod sidebar;
mod slash_handler;
mod startup;
mod tui_commands;
mod ui_actions;

use std::collections::VecDeque;
use std::sync::{Arc, atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering}};
use std::time::{Duration, Instant};

use crossterm::event::Event;
use stynx_agent::engine::QueryEngine;
use stynx_agent::permission::{ConfigAwarePermissionChecker, PromptChoice, PromptRequest};
use stynx_tools::{QuestionRequest, SharedQuestionBridge};

use super::agent_tool::InternTool;
use stynx_core::{Conversation, Provider};
use crate::tui::{TuiApp, UiAction};
use tokio::sync::oneshot;
use tokio::sync::mpsc;

use super::app_actions::save_session;
use super::skills::Skill;

use sidebar::{refresh_sidebar_sessions, EngineSlot};
use startup::{LoopChannels, apply_saved_settings, open_tui, start_input_channels};

struct AppLoop {
    engine: Arc<QueryEngine>,
    session_repo: Arc<dyn stynx_agent::sessions::SessionRepository>,
    provider: Arc<dyn Provider>,
    anthropic: Option<Arc<stynx_providers::AnthropicProvider>>,
    config: stynx_core::config::Settings,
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
    session_repo: Arc<dyn stynx_agent::sessions::SessionRepository>,
    provider: Arc<dyn Provider>,
    anthropic: Option<Arc<stynx_providers::AnthropicProvider>>,
    config: stynx_core::config::Settings,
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

    let Some(mut tui) = open_tui(&provider, &cwd) else { return; };
    tui.state.restore_conversation(&conversation);
    refresh_sidebar_sessions(&session_repo, &mut tui).await;
    apply_saved_settings(&mut tui, &provider, anthropic.as_ref());

    let LoopChannels { key_rx, stop, prompt_rx, question_rx } =
        start_input_channels(&pause_flag, &permission, ask_user_bridge_handle);

    let mut app = AppLoop {
        engine, session_repo, provider, anthropic, config, mode_flag, cwd, system_prompt,
        conversation, skills, pause_flag, permission, intern_tools,
        total_input, total_output, pinned_files, tui, key_rx, stop,
        engine_task: None, engine_started: None, last_event_at: None, tokens_at_start: (0, 0),
        prompt_rx, pending_prompt: None, question_rx, pending_question: None,
        queued_prompts: VecDeque::new(), deferred: VecDeque::new(), early_keys: VecDeque::new(),
        needs_draw: true, last_signature: 0u64,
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
        stynx_agent::truncus::capture(sid.as_deref(), &self.cwd, &self.conversation, true).await;
        crate::tui::persistence::save(&crate::tui::persistence::build_snapshot(&self.tui.state));
    }
}
