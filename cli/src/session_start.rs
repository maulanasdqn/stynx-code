use std::sync::Arc;

use stynx_agent::engine::run_session_start_hooks;
use stynx_agent::sessions::{FileSessionRepository, SessionRepository};
use stynx_core::config::HooksConfig;
use stynx_core::errors::AppError;
use stynx_core::{Conversation, Provider};

use crate::infrastructure::app_display::show_session_history;
use crate::infrastructure::terminal::{DIM, RESET, ask_resume, show_banner};

pub(crate) fn open_session_repo(cwd: &str) -> Arc<dyn SessionRepository> {
    match FileSessionRepository::new(cwd) {
        Ok(repo) => Arc::new(repo),
        Err(e) => {
            tracing::warn!("failed to init session repository: {e}");
            Arc::new(FileSessionRepository::with_dir(std::path::PathBuf::from(".stynx-code/projects/fallback")))
        }
    }
}

pub(crate) async fn show_session_start(cwd: &str, provider: &Arc<dyn Provider>, hooks: &HooksConfig) {
    let session_start_out = run_session_start_hooks(hooks).await;
    let model_id = provider.model_name();
    show_banner(cwd, &model_id);
    if !session_start_out.is_empty() { println!("  {DIM}{session_start_out}{RESET}\n"); }
}

pub(crate) async fn load_startup_conversation(
    session_repo: &Arc<dyn SessionRepository>,
    system_prompt: &str,
) -> Conversation {
    match stynx_agent::sessions::load_session(session_repo).await {
        Ok(Some(prev)) if !prev.messages.is_empty() => {
            if ask_resume() {
                let mut c = prev;
                if c.system.is_none() { c.system = Some(system_prompt.to_string()); }
                println!("  {DIM}↻ Session resumed ({} messages){RESET}\n", c.messages.len());
                show_session_history(&c.messages);
                c
            } else {
                start_fresh_session(session_repo).await;
                Conversation { system: Some(system_prompt.to_string()), ..Default::default() }
            }
        }
        Err(e) => {
            start_fresh_after_error(session_repo, e).await;
            Conversation { system: Some(system_prompt.to_string()), ..Default::default() }
        }
        _ => Conversation { system: Some(system_prompt.to_string()), ..Default::default() },
    }
}

async fn start_fresh_after_error(session_repo: &Arc<dyn SessionRepository>, err: AppError) {
    tracing::warn!("previous session could not be loaded, starting a new one: {err}");
    start_fresh_session(session_repo).await;
}

async fn start_fresh_session(session_repo: &Arc<dyn SessionRepository>) {
    match session_repo.new_session_id().await {
        Ok(id) => {
            if let Err(e) = session_repo.set_current(&id).await {
                tracing::warn!("failed to start a new session: {e}");
            }
        }
        Err(e) => tracing::warn!("failed to start a new session: {e}"),
    }
}
