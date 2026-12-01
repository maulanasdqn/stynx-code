mod history;

use std::collections::HashMap;
use std::sync::atomic::AtomicU8;
use std::sync::{Arc, Mutex as StdMutex};

use stynx_agent::engine::QueryEngine;
use stynx_agent::sessions::SessionRepository;
use stynx_agent::permission::PromptChoice;
use stynx_providers::AnthropicProvider;
use stynx_core::{Conversation, Provider};
use tokio::sync::{Mutex, oneshot};

use crate::domain::models::{InternSummary, SessionSettings};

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

pub fn build_session_settings(session: &Session) -> SessionSettings {
    let project_name = std::path::Path::new(&session.workspace_path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    SessionSettings {
        model_id: session.provider.model_name(),
        current_provider: session.provider_label.clone(),
        main_providers: stynx_agent::list_main_providers(),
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
        interns: list_interns(),
        thinking_enabled: session
            .anthropic
            .as_ref()
            .map(|provider| provider.thinking_enabled())
            .unwrap_or(false),
        workspace_path: session.workspace_path.clone(),
        project_name,
    }
}

pub fn list_interns() -> Vec<InternSummary> {
    stynx_agent::list_interns_current()
        .into_iter()
        .map(|intern| InternSummary {
            name: intern.name,
            provider: intern.provider,
            model: intern.model,
            description: intern.description,
            key_env: intern.key_env,
            available: intern.available,
        })
        .collect()
}

pub async fn start(
    workspace_path: Option<String>,
    provider: Option<String>,
    sink: crate::application::bridges::EventSink,
) -> Result<Arc<Session>, String> {
    let path = resolve_workspace_path(workspace_path)?;

    let mut options = stynx_agent::AppOptions::new(path.clone());
    options.provider_override = provider;
    let handles = stynx_agent::build_app(options).await?;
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

fn resolve_workspace_path(workspace_path: Option<String>) -> Result<String, String> {
    let path = match workspace_path {
        Some(path) if !path.trim().is_empty() => path,
        _ => std::env::current_dir()
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .to_string(),
    };
    Ok(path)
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

    pub fn set_mode(&self, mode: stynx_core::PermissionMode) {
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
}

pub fn build_user_message(
    text: &str,
    images: &[crate::domain::models::ImagePayload],
) -> Option<stynx_core::Message> {
    let mut content: Vec<stynx_core::ContentBlock> = images
        .iter()
        .map(|image| stynx_core::ContentBlock::Image {
            media_type: image.media_type.clone(),
            data: image.data.clone(),
        })
        .collect();
    if !text.trim().is_empty() {
        content.extend(stynx_agent::commands::expand_message_content(text));
    }
    (!content.is_empty())
        .then(|| stynx_core::Message { role: stynx_core::Role::User, content })
}
