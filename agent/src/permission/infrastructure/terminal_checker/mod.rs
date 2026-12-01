use std::collections::HashSet;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};

use stynx_core::errors::{AppError, AppResult};
use stynx_core::{PermissionChecker, PermissionDecision};
use serde_json::Value;

use crate::permission::application::{format_permission_prompt, format_permission_title};
use crate::permission::infrastructure::prompt_bridge::{OptionalBridge, PromptBridge, PromptChoice, SharedBridge};

mod terminal_menu;

use terminal_menu::{SelectResult, ask_in_terminal};

fn build_input_signature(tool_name: &str, input: &Value) -> String {
    match tool_name {
        "bash" => {
            let cmd = input.get("command").and_then(|v| v.as_str()).unwrap_or("");
            let first = cmd.split_whitespace().next().unwrap_or("*");
            format!("bash|{first}")
        }
        "file_edit" | "file_write" | "read" => {
            let path = input.get("file_path").and_then(|v| v.as_str()).unwrap_or("*");
            format!("{tool_name}|{path}")
        }
        other => format!("{other}|*"),
    }
}

fn format_signature_label(tool_name: &str, input: &Value) -> String {
    match tool_name {
        "bash" => {
            let cmd = input.get("command").and_then(|v| v.as_str()).unwrap_or("");
            let first = cmd.split_whitespace().next().unwrap_or("");
            if first.is_empty() {
                format!("`bash` (any command)")
            } else {
                format!("`bash {first} ...` commands")
            }
        }
        "file_edit" | "file_write" | "read" => {
            let path = input.get("file_path").and_then(|v| v.as_str()).unwrap_or("");
            if path.is_empty() {
                format!("`{tool_name}` (any path)")
            } else {
                format!("`{tool_name}` on `{path}`")
            }
        }
        other => format!("`{other}`"),
    }
}

pub struct InteractivePermissionChecker {
    paused: Arc<AtomicBool>,
    session_allowed: Arc<Mutex<HashSet<String>>>,
    prompt_lock: Arc<tokio::sync::Mutex<()>>,
    bridge: SharedBridge,
}

impl InteractivePermissionChecker {
    pub fn new() -> Self {
        Self {
            paused: Arc::new(AtomicBool::new(false)),
            session_allowed: Arc::new(Mutex::new(HashSet::new())),
            prompt_lock: Arc::new(tokio::sync::Mutex::new(())),
            bridge: Arc::new(OptionalBridge::new()),
        }
    }

    pub fn with_flag(paused: Arc<AtomicBool>) -> Self {
        Self {
            paused,
            session_allowed: Arc::new(Mutex::new(HashSet::new())),
            prompt_lock: Arc::new(tokio::sync::Mutex::new(())),
            bridge: Arc::new(OptionalBridge::new()),
        }
    }

    pub fn pause_flag(&self) -> Arc<AtomicBool> {
        self.paused.clone()
    }

    pub fn bridge_handle(&self) -> SharedBridge {
        self.bridge.clone()
    }
}

impl Default for InteractivePermissionChecker {
    fn default() -> Self { Self::new() }
}

struct PermissionPrompt {
    title: String,
    detail: String,
    allow_scope: String,
    tool_name: String,
    signature: String,
}

impl InteractivePermissionChecker {
    async fn ask_through_bridge(&self, bridge: PromptBridge, prompt: PermissionPrompt) -> PermissionDecision {
        let _guard = self.prompt_lock.lock().await;
        let PermissionPrompt { title, detail, allow_scope, tool_name, signature } = prompt;
        let scoped_detail = format!("{detail}\n\n(\"don't ask again\" only covers {allow_scope})");
        let choice = bridge.ask(title, scoped_detail).await;
        match choice {
            Some(PromptChoice::AllowOnce) => PermissionDecision::Allow,
            Some(PromptChoice::AllowAlways) => {
                self.session_allowed.lock().unwrap().insert(signature);
                PermissionDecision::Allow
            }
            Some(PromptChoice::Deny) | None => PermissionDecision::Deny(format!(
                "user denied permission for \"{tool_name}\""
            )),
        }
    }

    async fn ask_through_terminal(&self, prompt: PermissionPrompt) -> AppResult<PermissionDecision> {
        let paused = self.paused.clone();
        let session_allowed = self.session_allowed.clone();

        let _guard = self.prompt_lock.lock().await;

        let PermissionPrompt { title, detail, allow_scope, tool_name, signature } = prompt;
        let tool_name_for_deny = tool_name.clone();
        let decision = tokio::task::spawn_blocking(move || -> AppResult<SelectResult> {
            paused.store(true, Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_millis(80));
            let result = ask_in_terminal(&title, &detail, &tool_name, &allow_scope);
            paused.store(false, Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_millis(50));
            result
        })
        .await
        .map_err(|e| AppError::Tool(format!("permission task failed: {e}")))??;

        match decision {
            SelectResult::AllowOnce => Ok(PermissionDecision::Allow),
            SelectResult::AllowAlways => {
                session_allowed.lock().unwrap().insert(signature);
                Ok(PermissionDecision::Allow)
            }
            SelectResult::Deny => Ok(PermissionDecision::Deny(
                format!("user denied permission for \"{tool_name_for_deny}\""),
            )),
        }
    }
}

#[async_trait::async_trait]
impl PermissionChecker for InteractivePermissionChecker {
    async fn validate(&self, tool_name: &str, input: &Value) -> AppResult<PermissionDecision> {
        let sig = build_input_signature(tool_name, input);
        if self.session_allowed.lock().unwrap().contains(&sig) {
            return Ok(PermissionDecision::Allow);
        }

        let detail = format_permission_prompt(tool_name, input);
        let title = format_permission_title(tool_name);
        let allow_scope = format_signature_label(tool_name, input);
        let prompt = PermissionPrompt {
            title,
            detail,
            allow_scope,
            tool_name: tool_name.to_string(),
            signature: sig,
        };

        if let Some(bridge) = self.bridge.get() {
            return Ok(self.ask_through_bridge(bridge, prompt).await);
        }

        self.ask_through_terminal(prompt).await
    }
}
