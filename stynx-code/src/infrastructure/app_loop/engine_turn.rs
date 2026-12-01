use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use stynx_code_types::Conversation;
use stynx_code_tui::UiAction;

use crate::infrastructure::app_actions::save_session;

use super::AppLoop;
use super::display::{format_elapsed, format_tokens};
use super::sidebar::{refresh_sidebar_sessions, spawn_engine};

struct TurnUsage {
    elapsed: Duration,
    input_tokens: u64,
    output_tokens: u64,
}

impl AppLoop {
    pub(super) async fn update_engine_task(&mut self) {
        let Some((task, ev_rx, _)) = &mut self.engine_task else {
            return;
        };
        let had_event = {
            let mut any = false;
            while let Ok(ev) = ev_rx.try_recv() {
                self.tui.state.apply_engine_event(ev);
                any = true;
            }
            any
        };
        if had_event { self.last_event_at = Some(Instant::now()); self.needs_draw = true; }

        if let Some(started) = self.engine_started {
            self.tui.state.elapsed_secs = started.elapsed().as_secs();
        }

        if self.tui.state.is_streaming && !self.tui.state.stale_warned {
            let silence = self.last_event_at.map(|t| t.elapsed()).unwrap_or(Duration::ZERO);
            if silence > Duration::from_secs(30) {
                self.tui.state.stale_warned = true;
                self.tui.state.toasts.show_warning("model silent for 30s — press Esc to interrupt");
            }
        }

        if task.is_finished() {
            self.apply_engine_result().await;
        }
    }

    async fn apply_engine_result(&mut self) {
        let (task, _, pre) = self.engine_task.take().unwrap();

        self.reset_turn_state();
        let usage = self.measure_turn_usage();
        let result = task.await;
        let interrupted = match &result {
            Ok(Err(e)) => e.is_interrupted(),
            Err(e) => e.is_cancelled(),
            Ok(Ok(_)) => false,
        };
        if interrupted {
            self.apply_interrupted_turn(pre, usage.elapsed);
        } else { match result {
            Ok(Ok(updated)) => self.save_completed_turn(updated, usage).await,
            Ok(Err(e)) => {
                self.tui.state.push_system_message(format!("Error: {e}"));
                self.tui.state.toasts.show_error(format!("failed · {}", format_elapsed(usage.elapsed)));
                self.conversation = pre;
            }
            Err(_) => { self.conversation = pre; }
        } }
        self.tui.state.is_streaming = false;
        self.needs_draw = true;

        if let Some(next) = self.queued_prompts.pop_front() {
            self.deferred.push_back(UiAction::Submit(next));
        }
    }

    fn reset_turn_state(&mut self) {
        if self.pending_prompt.take().is_some() || self.pending_question.take().is_some() {
            if matches!(&self.tui.state.modal.active,
                Some(stynx_code_tui::ModalKind::Permission { .. })
                | Some(stynx_code_tui::ModalKind::Input { .. }))
            {
                self.tui.state.modal.close();
            }
        }
        self.tui.state.is_pending = false;
        self.tui.state.stale_warned = false;
        self.tui.state.elapsed_secs = 0;
        self.last_event_at = None;
    }

    fn measure_turn_usage(&mut self) -> TurnUsage {
        let elapsed = self.engine_started.take()
            .map(|t| t.elapsed())
            .unwrap_or(std::time::Duration::ZERO);
        let (start_in, start_out) = std::mem::take(&mut self.tokens_at_start);
        let in_delta = self.total_input.load(Ordering::Relaxed).saturating_sub(start_in);
        let out_delta = self.total_output.load(Ordering::Relaxed).saturating_sub(start_out);
        TurnUsage { elapsed, input_tokens: in_delta, output_tokens: out_delta }
    }

    fn apply_interrupted_turn(&mut self, pre: Conversation, elapsed: Duration) {
        self.conversation = pre;
        if let Some(m) = self.tui.state.conversation.messages.last_mut() { m.is_streaming = false; }
        self.tui.state.live_thinking.clear();
        let model = stynx_code_tui::widgets::status_line::format_model_name(&self.tui.state.model_name);
        self.tui.state.set_turn_footer(format!("{model} · {} · interrupted", format_elapsed(elapsed)));
    }

    async fn save_completed_turn(&mut self, updated: Conversation, usage: TurnUsage) {
        if updated.messages.len() <= self.conversation.messages.len() {
            save_session(&self.session_repo, &self.conversation).await;
            if let Ok(id) = self.session_repo.new_session_id().await {
                let _ = self.session_repo.set_current(&id).await;
                self.tui.state.sidebar.session_id = id;
            }
            refresh_sidebar_sessions(&self.session_repo, &mut self.tui).await;
        }
        self.conversation = updated;
        save_session(&self.session_repo, &self.conversation).await;
        let sid = self.session_repo.current().await.ok().flatten();
        stynx_code_truncus::capture(sid.as_deref(), &self.cwd, &self.conversation, false).await;
        let footer = format!(
            "{} · {} · {} in / {} out",
            stynx_code_tui::widgets::status_line::format_model_name(&self.tui.state.model_name),
            format_elapsed(usage.elapsed),
            format_tokens(usage.input_tokens),
            format_tokens(usage.output_tokens),
        );
        self.tui.state.set_turn_footer(footer);
    }

    pub(super) fn start_turn(&mut self, text: &str) {
        self.engine_task = spawn_engine(text, &mut self.conversation, &mut self.tui, &self.engine, &self.total_input, &self.total_output);
        self.engine_started = Some(std::time::Instant::now());
        self.last_event_at = Some(Instant::now());
        self.tokens_at_start = (self.total_input.load(Ordering::Relaxed), self.total_output.load(Ordering::Relaxed));
        self.tui.state.is_pending = true;
        self.tui.state.stale_warned = false;
    }

    pub(super) fn stop_turn(&mut self) {
        if let Some((task, _, _)) = self.engine_task.as_ref() {
            task.abort();
            self.tui.state.is_streaming = false;
            self.tui.state.is_pending = false;
            self.tui.state.stale_warned = false;
            self.tui.state.elapsed_secs = 0;
            self.tui.state.sub_agents.clear();
            self.last_event_at = None;
        }

        self.pending_prompt.take();
        self.pending_question.take();
        self.tui.state.modal.close();
    }
}
