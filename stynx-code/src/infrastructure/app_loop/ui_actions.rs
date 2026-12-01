use std::ops::ControlFlow;
use std::sync::atomic::Ordering;

use stynx_code_types::PermissionMode;
use stynx_code_tui::state::InputKind;
use stynx_code_tui::{EventRouter, UiAction};

use crate::infrastructure::app_actions::expand_with_pins;
use crate::infrastructure::command_types::CommandAction;
use crate::infrastructure::terminal::set_current_model;

use super::sidebar::refresh_sidebar_sessions;
use super::{AppLoop, slash_handler};

impl AppLoop {
    pub(super) async fn run_pending_actions(&mut self) {
        loop {
            let next_key = self.early_keys.pop_front().or_else(|| self.key_rx.try_recv().ok());
            let action = match next_key {
                Some(ev) => EventRouter::apply_event(ev, &mut self.tui.state),
                None => match self.deferred.pop_front() {
                    Some(a) => a,
                    None => break,
                },
            };
            self.needs_draw = true;
            if self.apply_action(action).await.is_break() {
                break;
            }
        }
    }

    async fn apply_action(&mut self, action: UiAction) -> ControlFlow<()> {
        match action {
            UiAction::Submit(text) if self.engine_task.is_none() => return self.dispatch_prompt(text).await,
            UiAction::Submit(text) => self.push_queued_prompt(text),
            UiAction::CyclePermissionMode => {
                let next = PermissionMode::load(&self.mode_flag).next();
                next.apply_to(&self.mode_flag);
                self.tui.state.permission_mode = next.label().to_string();
            }
            UiAction::SelectModel(model_id) => self.apply_model_choice(&model_id),
            UiAction::SelectSession(session_id) => self.load_session(session_id).await,
            UiAction::ToggleSidebar => {
                self.tui.state.sidebar.visible = !self.tui.state.sidebar.visible;
                let label = if self.tui.state.sidebar.visible { "sidebar shown" } else { "sidebar hidden" };
                self.tui.state.toasts.show_notice(label);
            }
            UiAction::PermissionDecision(choice) => self.send_permission_decision(choice),
            UiAction::RunCommand(name) => self.run_command(name.as_str()).await,
            UiAction::InputConfirmed { kind, value } => match kind {
                InputKind::SessionRename => self.rename_session(value).await,
                InputKind::AskUserQuestion => self.send_question_answer(value),
            },
            UiAction::Interrupt => self.stop_turn(),
            UiAction::Quit => { self.stop.store(true, Ordering::Relaxed); return ControlFlow::Break(()); }
            _ => {}
        }
        ControlFlow::Continue(())
    }

    async fn dispatch_prompt(&mut self, text: String) -> ControlFlow<()> {
        let trimmed = text.trim().to_string();
        if let Some(rest) = trimmed.strip_prefix("/intern-bench").or_else(|| trimmed.strip_prefix("/bench")) {
            self.run_bench_command(rest.trim()).await;
            return ControlFlow::Continue(());
        }
        if let Some(rest) = trimmed.strip_prefix("/intern") {
            self.run_intern_command(rest.trim()).await;
            return ControlFlow::Continue(());
        }
        if trimmed.starts_with('/') {
            return self.run_slash_command(&trimmed).await;
        }
        let expanded = expand_with_pins(&trimmed, &self.pinned_files);
        self.start_turn(&expanded);
        ControlFlow::Continue(())
    }

    async fn run_slash_command(&mut self, trimmed: &str) -> ControlFlow<()> {
        let action = slash_handler::run_tui_slash_command(trimmed, &self.provider, self.anthropic.as_deref(), &self.config, &self.mode_flag,
            &self.system_prompt, &self.cwd, &self.conversation, &self.skills, &mut self.pinned_files, &mut self.tui).await;
        match action {
            Some(CommandAction::ReplaceConversation(c)) => {
                self.tui.state.restore_conversation(&c);
                self.conversation = c;
            }
            Some(CommandAction::SendToEngine(msg, tools)) => {
                if !tools.is_empty() { self.permission.set_skill_allow_rules(tools); }
                self.start_turn(&msg);
                self.permission.clear_skill_allow_rules();
            }
            Some(CommandAction::Output(t)) => self.tui.state.push_system_message(t.trim_end()),
            Some(CommandAction::Quit) => { self.stop.store(true, Ordering::Relaxed); return ControlFlow::Break(()); }
            Some(CommandAction::Continue) | None => {}
        }
        ControlFlow::Continue(())
    }

    fn push_queued_prompt(&mut self, text: String) {
        let trimmed = text.trim().to_string();
        if !trimmed.is_empty() {
            self.queued_prompts.push_back(trimmed);
            self.tui.state.toasts.show_notice(format!(
                "queued — will send after current response ({} pending)",
                self.queued_prompts.len(),
            ));
        }
    }

    fn apply_model_choice(&mut self, model_id: &str) {
        self.provider.set_model(model_id);
        let effective = self.provider.model_name();
        self.tui.state.model_name = effective.clone();
        self.tui.state.context_window = self.provider.context_window();
        self.tui.state.push_recent_model(&effective);
        set_current_model(&effective);
        self.tui.state.toasts.show_success(format!("model → {effective}"));
    }

    async fn load_session(&mut self, session_id: String) {
        match self.session_repo.load(&session_id).await {
            Ok(Some(loaded)) => {
                self.tui.state.restore_conversation(&loaded);
                self.conversation = loaded;
                let _ = self.session_repo.set_current(&session_id).await;
                self.tui.state.sidebar.session_id = session_id.clone();
                refresh_sidebar_sessions(&self.session_repo, &mut self.tui).await;
                self.tui.state.toasts.show_success(format!("switched → {}", &self.tui.state.sidebar.title));
            }
            Ok(None) => self.tui.state.toasts.show_warning("session not found"),
            Err(e) => self.tui.state.toasts.show_error(format!("load failed: {e}")),
        }
    }

    async fn rename_session(&mut self, value: String) {
        let id = self.tui.state.sidebar.session_id.clone();
        if !id.is_empty() {
            self.rename_stored_session(&id, &value).await;
        }
        self.tui.state.sidebar.title = value.clone();
        refresh_sidebar_sessions(&self.session_repo, &mut self.tui).await;
        self.tui.state.toasts.show_success(format!("renamed → {value}"));
    }

    async fn rename_stored_session(&self, id: &str, value: &str) {
        if let Err(e) = self.session_repo.rename(id, value).await {
            tracing::warn!("rename failed: {e}");
        }
    }
}
