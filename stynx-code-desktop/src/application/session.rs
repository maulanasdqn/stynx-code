use std::collections::HashMap;
use std::sync::atomic::AtomicU8;
use std::sync::{Arc, Mutex as StdMutex};

use stynx_code_engine::QueryEngine;
use stynx_code_memory::SessionRepository;
use stynx_code_permission::PromptChoice;
use stynx_code_provider::AnthropicProvider;
use stynx_code_types::{Conversation, Provider};
use tokio::sync::{Mutex, oneshot};

use crate::domain::models::{InternInfo, SessionInfo};

pub type PromptResponders = Arc<StdMutex<HashMap<u64, oneshot::Sender<PromptChoice>>>>;
pub type QuestionResponders = Arc<StdMutex<HashMap<u64, oneshot::Sender<Option<String>>>>>;
pub type WorkspaceResponders = Arc<StdMutex<HashMap<u64, oneshot::Sender<String>>>>;

pub struct Session {
    pub engine: Arc<QueryEngine>,
    pub conversation: Arc<Mutex<Conversation>>,
    pub mode_flag: Arc<AtomicU8>,
    pub provider: Arc<dyn Provider>,
    pub provider_label: String,
    pub system_prompt: String,
    pub workspace_path: String,
    pub anthropic: Option<Arc<AnthropicProvider>>,
    pub session_repo: Arc<dyn SessionRepository>,
    pub current_session_id: Arc<StdMutex<Option<String>>>,
    pub prompt_responders: PromptResponders,
    pub question_responders: QuestionResponders,
    pub workspace_responders: WorkspaceResponders,
    pub current_task: Arc<StdMutex<Option<tokio::task::AbortHandle>>>,
}

pub fn session_info(session: &Session) -> SessionInfo {
    let project_name = std::path::Path::new(&session.workspace_path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    SessionInfo {
        model_id: session.provider.model_name(),
        current_provider: session.provider_label.clone(),
        main_providers: stynx_code_app::list_main_providers(),
        claude_available: session.anthropic.is_some(),
        claude_models: vec![
            "claude-opus-5-5".to_string(),
            "claude-fable-5-1".to_string(),
            "claude-sonnet-5-5".to_string(),
            "claude-haiku-5-5".to_string(),
            "claude-opus-4-8".to_string(),
            "claude-opus-4-6[1m]".to_string(),
            "claude-sonnet-4-6".to_string(),
        ],
        deepseek_models: vec!["deepseek-v4-pro".to_string(), "deepseek-v4-flash".to_string()],
        interns: current_interns(),
        thinking_enabled: session
            .anthropic
            .as_ref()
            .map(|provider| provider.thinking_enabled())
            .unwrap_or(false),
        workspace_path: session.workspace_path.clone(),
        project_name,
    }
}

pub fn current_interns() -> Vec<InternInfo> {
    stynx_code_app::list_interns_current()
        .into_iter()
        .map(|intern| InternInfo {
            name: intern.name,
            provider: intern.provider,
            model: intern.model,
            description: intern.description,
            key_env: intern.key_env,
            available: intern.available,
        })
        .collect()
}

/// Builds the engine for `workspace_path` and wires its prompt bridges to
/// `sink`. Port of the old `init_session` Tauri command.
pub async fn start(
    workspace_path: Option<String>,
    provider: Option<String>,
    sink: crate::application::bridges::EventSink,
) -> Result<Arc<Session>, String> {
    let path = match workspace_path {
        Some(path) if !path.trim().is_empty() => path,
        _ => std::env::current_dir()
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .to_string(),
    };

    let mut options = stynx_code_app::AppOptions::new(path.clone());
    options.provider_override = provider;
    let handles = stynx_code_app::build_app(options).await?;
    let responders = crate::application::bridges::install(&handles, sink);

    let system_prompt = handles.system_prompt;
    let anthropic = handles.anthropic.clone();
    if let Some(provider) = &anthropic {
        provider.set_max_tokens(16000);
        provider.set_thinking_budget(8000);
    }

    Ok(Arc::new(Session {
        engine: handles.engine,
        conversation: Arc::new(Mutex::new(Conversation {
            system: Some(system_prompt.clone()),
            messages: Vec::new(),
        })),
        mode_flag: handles.mode_flag,
        provider: handles.provider,
        provider_label: handles.provider_label,
        system_prompt,
        workspace_path: path,
        anthropic,
        session_repo: handles.session_repo,
        current_session_id: Arc::new(StdMutex::new(None)),
        prompt_responders: responders.prompt,
        question_responders: responders.question,
        workspace_responders: responders.workspace,
        current_task: Arc::new(StdMutex::new(None)),
    }))
}

impl Session {
    pub fn cancel(&self) {
        if let Some(handle) = self.current_task.lock().unwrap().take() {
            handle.abort();
        }
    }

    pub fn respond_permission(&self, id: u64, choice: PromptChoice) {
        if let Some(responder) = self.prompt_responders.lock().unwrap().remove(&id) {
            let _ = responder.send(choice);
        }
    }

    pub fn respond_ask_user(&self, id: u64, answer: Option<String>) {
        if let Some(responder) = self.question_responders.lock().unwrap().remove(&id) {
            let _ = responder.send(answer);
        }
    }

    pub fn respond_workspace_message(&self, id: u64, reply: String) {
        if let Some(responder) = self.workspace_responders.lock().unwrap().remove(&id) {
            let _ = responder.send(reply);
        }
    }

    pub fn set_model(&self, model: &str) -> String {
        self.provider.set_model(model);
        self.provider.model_name()
    }

    pub fn set_mode(&self, mode: stynx_code_types::PermissionMode) {
        self.mode_flag.store(mode as u8, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn set_thinking(&self, enabled: bool) {
        let Some(provider) = &self.anthropic else { return };
        if enabled {
            provider.set_max_tokens(16000);
            provider.set_thinking_budget(8000);
        } else if provider.thinking_enabled() {
            provider.toggle_thinking();
        }
    }

    pub async fn list_sessions(&self) -> Vec<crate::domain::models::SessionSummary> {
        self.session_repo
            .list()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|summary| crate::domain::models::SessionSummary {
                id: summary.id,
                title: summary.title,
                updated_at: summary.updated_at,
                message_count: summary.message_count as u32,
            })
            .collect()
    }

    pub async fn load_session(&self, id: &str) -> Vec<crate::domain::models::Turn> {
        let loaded = self.session_repo.load(id).await.ok().flatten();
        let _ = self.session_repo.set_current(id).await;
        let Some(mut conversation) = loaded else { return Vec::new() };
        if conversation.system.is_none() {
            conversation.system = Some(self.system_prompt.clone());
        }
        let turns = crate::application::replay::replay(&conversation);
        *self.current_session_id.lock().unwrap() = Some(id.to_string());
        *self.conversation.lock().await = conversation;
        turns
    }

    pub async fn new_session(&self) {
        *self.current_session_id.lock().unwrap() = None;
        *self.conversation.lock().await =
            Conversation { system: Some(self.system_prompt.clone()), messages: Vec::new() };
    }

    pub async fn delete_session(&self, id: &str) {
        let _ = self.session_repo.delete(id).await;
    }
}

/// Builds the user message for `text` plus pasted images, expanding slash
/// commands the same way the TUI does.
pub fn user_message(
    text: &str,
    images: &[crate::domain::models::ImagePayload],
) -> Option<stynx_code_types::Message> {
    let mut content: Vec<stynx_code_types::ContentBlock> = images
        .iter()
        .map(|image| stynx_code_types::ContentBlock::Image {
            media_type: image.media_type.clone(),
            data: image.data.clone(),
        })
        .collect();
    if !text.trim().is_empty() {
        content.extend(stynx_code_commands::expand_message_content(text));
    }
    (!content.is_empty())
        .then(|| stynx_code_types::Message { role: stynx_code_types::Role::User, content })
}
