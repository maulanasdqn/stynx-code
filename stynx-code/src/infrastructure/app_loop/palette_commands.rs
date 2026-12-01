use std::sync::Arc;

use stynx_code_tui::state::InputKind;

use crate::infrastructure::app_actions::save_session;
use crate::infrastructure::terminal::set_current_model;

use super::AppLoop;
use super::display::export_transcript;
use super::sidebar::refresh_sidebar_sessions;

impl AppLoop {
    pub(super) async fn run_command(&mut self, name: &str) {
        match name {
            "session.new" => self.start_new_session().await,
            "session.compact" => self.compact_session().await,
            "session.export" => {
                match export_transcript(&self.conversation, &self.cwd).await {
                    Ok(path) => self.tui.state.toasts.show_success(format!("exported → {path}")),
                    Err(e) => self.tui.state.toasts.show_error(format!("export failed: {e}")),
                }
            }
            "model.cycle_recent" => self.set_recent_model(),
            "help.show" => {
                let skill_pairs = self.list_skill_pairs();
                stynx_code_tui::dialogs::open_help(&mut self.tui.state, &skill_pairs);
            }
            "status.show" => {
                let intern_labels: Vec<String> = self.intern_tools.iter()
                    .map(|t| t.label().to_string()).collect();
                stynx_code_tui::dialogs::open_status(&mut self.tui.state, &intern_labels);
            }
            "skills.show" => {
                let skill_pairs = self.list_skill_pairs();
                stynx_code_tui::dialogs::open_skill_picker(&mut self.tui.state, &skill_pairs);
            }
            "session.rename" => {
                let current = self.tui.state.sidebar.title.clone();
                self.tui.state.modal.open_input(
                    "Rename session",
                    "New title:",
                    current,
                    InputKind::SessionRename,
                );
            }
            _ => {}
        }
    }

    fn list_skill_pairs(&self) -> Vec<(String, String)> {
        self.skills
            .iter()
            .filter(|s| s.user_invocable)
            .map(|s| (s.name.clone(), s.description.clone()))
            .collect()
    }

    async fn start_new_session(&mut self) {
        self.conversation = stynx_code_types::Conversation {
            system: Some(self.system_prompt.clone()),
            ..Default::default()
        };
        self.tui.state.conversation.messages.clear();
        self.tui.state.total_cost = 0.0;
        self.tui.state.total_input = 0;
        self.tui.state.total_output = 0;
        match self.session_repo.new_session_id().await {
            Ok(id) => {
                let _ = self.session_repo.set_current(&id).await;
                self.save_new_session(&id).await;
                self.tui.state.sidebar.title = "New session".to_string();
                self.tui.state.sidebar.session_id = id;
                refresh_sidebar_sessions(&self.session_repo, &mut self.tui).await;
                self.tui.state.toasts.show_success("new session");
            }
            Err(e) => {
                self.tui.state.toasts.show_error(format!("new session failed: {e}"));
            }
        }
    }

    async fn save_new_session(&self, id: &str) {
        if let Err(e) = self.session_repo.save(Some(id), &self.conversation).await {
            tracing::warn!("save new session failed: {e}");
        }
    }

    async fn compact_session(&mut self) {
        self.tui.state.push_system_message("compacting…");
        let provider_dyn: Arc<dyn stynx_code_types::Provider> = self.provider.clone();
        match stynx_code_compact::FullCompactor::new()
            .compact(&self.conversation, provider_dyn.as_ref())
            .await
        {
            Ok(compacted) => {
                save_session(&self.session_repo, &self.conversation).await;
                if let Ok(id) = self.session_repo.new_session_id().await {
                    let _ = self.session_repo.set_current(&id).await;
                    self.tui.state.sidebar.session_id = id;
                }
                let new_count = compacted.messages.len();
                self.tui.state.restore_conversation(&compacted);
                self.conversation = compacted;
                save_session(&self.session_repo, &self.conversation).await;
                refresh_sidebar_sessions(&self.session_repo, &mut self.tui).await;
                self.tui.state.push_system_message(format!(
                    "compacted → {new_count} messages"
                ));
            }
            Err(e) => self.tui.state.push_system_message(format!("compact failed: {e}")),
        }
    }

    fn set_recent_model(&mut self) {
        if let Some(next) = self.tui.state.cycle_recent_model() {
            self.provider.set_model(&next);
            let effective = self.provider.model_name();
            self.tui.state.model_name = effective.clone();
            self.tui.state.context_window = self.provider.context_window();
            set_current_model(&effective);
            self.tui.state.push_system_message(format!("model → {effective}"));
        } else {
            self.tui.state.push_system_message("no other recent model");
        }
    }
}
