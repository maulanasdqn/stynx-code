use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

use stynx_code_auth::Credential;
use stynx_code_types::PermissionMode;
use reqwest::Client;

mod credential;
mod streaming;
mod usage;

pub use usage::{ExtraUsage, RateLimit, Utilization};

const DEFAULT_MODEL: &str = "claude-opus-5-5";
pub(crate) const OAUTH_DEFAULT_MODEL: &str = "claude-opus-4-8";
const OPUS_MODEL: &str = "claude-opus-4-8";
pub(crate) const MAX_TOKENS: u32 = 4096;

pub(crate) const OAUTH_BETA_HEADER: &str = "oauth-2025-04-20,interleaved-thinking-2025-05-14,claude-code-20250219,prompt-caching-2024-07-31";
pub(crate) const EFFORT_BETA_HEADER: &str = "effort-2025-11-24";
pub(crate) const LONG_CONTEXT_BETA_HEADER: &str = "context-1m-2025-08-07";
const CONTEXT_1M_SUFFIX: &str = "[1m]";

pub(crate) fn split_context_suffix(model: &str) -> (&str, bool) {
    match model.strip_suffix(CONTEXT_1M_SUFFIX) {
        Some(base) => (base.trim_end(), true),
        None => (model, false),
    }
}

pub(crate) fn is_native_1m(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    ["opus-4-7", "opus-4-8", "opus-5", "sonnet-5", "haiku-5", "fable-5", "mythos-5"]
        .iter()
        .any(|family| m.contains(family))
}
pub(crate) const BILLING_HEADER_LINE: &str = "x-anthropic-billing-header: cc_version=2.1.87.d34; cc_entrypoint=cli;";

pub struct AnthropicProvider {
    client: Client,
    credential: std::sync::RwLock<Credential>,
    model: std::sync::Mutex<String>,
    mode: Arc<AtomicU8>,
    thinking: Arc<AtomicBool>,
    max_tokens: AtomicU32,
    thinking_budget: std::sync::Mutex<Option<u32>>,
    effort: std::sync::Mutex<Option<String>>,
}

impl AnthropicProvider {
    pub fn new(credential: Credential, mode: Arc<AtomicU8>) -> Self {
        let default_model = if credential.is_oauth() {
            OAUTH_DEFAULT_MODEL
        } else {
            DEFAULT_MODEL
        };

        let client = Client::builder()
            .connect_timeout(std::time::Duration::from_secs(30))
            .pool_idle_timeout(std::time::Duration::from_secs(90))
            .tcp_keepalive(std::time::Duration::from_secs(60))
            .read_timeout(std::time::Duration::from_secs(180))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            client,
            model: std::sync::Mutex::new(default_model.to_string()),
            credential: std::sync::RwLock::new(credential),
            mode,
            thinking: Arc::new(AtomicBool::new(false)),
            max_tokens: AtomicU32::new(MAX_TOKENS),
            thinking_budget: std::sync::Mutex::new(None),
            effort: std::sync::Mutex::new(None),
        }
    }

    pub fn set_model(&self, model: &str) {
        if let Ok(mut m) = self.model.lock() {
            *m = model.to_string();
        }
    }

    pub fn set_max_tokens(&self, n: u32) {
        self.max_tokens.store(n, Ordering::Relaxed);
    }

    pub fn set_thinking_budget(&self, budget: u32) {
        self.thinking.store(true, Ordering::Relaxed);
        *self.thinking_budget.lock().unwrap() = Some(budget);
    }

    pub fn set_effort(&self, effort: &str) {
        self.thinking.store(true, Ordering::Relaxed);
        *self.effort.lock().unwrap() = Some(effort.to_string());
    }

    pub fn get_effort(&self) -> Option<String> {
        self.effort.lock().ok().and_then(|g| g.clone())
    }

    pub fn clear_effort(&self) {
        *self.effort.lock().unwrap() = None;
    }

    pub fn model_name(&self) -> String {
        self.effective_model()
    }

    pub fn toggle_thinking(&self) -> bool {
        let current = self.thinking.load(Ordering::Relaxed);
        let next = !current;
        self.thinking.store(next, Ordering::Relaxed);
        next
    }

    pub fn thinking_enabled(&self) -> bool {
        self.thinking.load(Ordering::Relaxed)
    }

    pub fn is_oauth(&self) -> bool {
        self.credential_snapshot().is_oauth()
    }

    fn effective_model(&self) -> String {
        let stored = self.model.lock().map(|m| m.clone()).unwrap_or_default();
        match stored.as_str() {
            "opusplan" => {
                if PermissionMode::load(&self.mode) == PermissionMode::Plan {
                    OPUS_MODEL.to_string()
                } else if self.credential_snapshot().is_oauth() {
                    OAUTH_DEFAULT_MODEL.to_string()
                } else {
                    DEFAULT_MODEL.to_string()
                }
            }
            _ => stored,
        }
    }
}
