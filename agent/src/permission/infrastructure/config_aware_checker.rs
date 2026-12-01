use std::sync::{Arc, RwLock, atomic::{AtomicBool, AtomicU8}};

use stynx_core::config::PermissionSettings;
use stynx_core::errors::AppResult;
use stynx_core::{PermissionChecker, PermissionDecision, PermissionMode};
use serde_json::Value;

use crate::permission::application::pattern_matcher::{parse_rule, is_rule_matched};
use crate::permission::infrastructure::InteractivePermissionChecker;
use crate::permission::infrastructure::prompt_bridge::PromptBridge;

pub struct ConfigAwarePermissionChecker {
    settings: PermissionSettings,
    interactive: InteractivePermissionChecker,
    mode: Arc<AtomicU8>,

    skill_allow_rules: RwLock<Vec<String>>,
}

impl ConfigAwarePermissionChecker {
    pub fn new(settings: PermissionSettings, mode: Arc<AtomicU8>) -> Self {
        Self { settings, interactive: InteractivePermissionChecker::new(), mode, skill_allow_rules: RwLock::new(Vec::new()) }
    }

    pub fn new_with_pause(settings: PermissionSettings, mode: Arc<AtomicU8>, paused: Arc<AtomicBool>) -> Self {
        Self { settings, interactive: InteractivePermissionChecker::with_flag(paused), mode, skill_allow_rules: RwLock::new(Vec::new()) }
    }

    pub fn pause_flag(&self) -> Arc<AtomicBool> {
        self.interactive.pause_flag()
    }

    pub fn install_prompt_bridge(&self, bridge: PromptBridge) {
        self.interactive.bridge_handle().set(bridge);
    }

    pub fn set_skill_allow_rules(&self, rules: Vec<String>) {
        *self.skill_allow_rules.write().unwrap() = rules;
    }

    pub fn clear_skill_allow_rules(&self) {
        self.skill_allow_rules.write().unwrap().clear();
    }
}

#[async_trait::async_trait]
impl PermissionChecker for ConfigAwarePermissionChecker {
    async fn validate(&self, tool_name: &str, input: &Value) -> AppResult<PermissionDecision> {
        let mode = PermissionMode::load(&self.mode);
        for rule_str in &self.settings.deny {
            if is_rule_matched(&parse_rule(rule_str), tool_name, input) {
                return Ok(PermissionDecision::Deny(format!("denied by config rule: {rule_str}")));
            }
        }
        if mode == PermissionMode::AutoAccept || mode == PermissionMode::Bypass {
            return Ok(PermissionDecision::Allow);
        }
        if mode == PermissionMode::Plan {
            return Ok(PermissionDecision::Deny("plan mode: only read-only tools allowed".into()));
        }
        for rule_str in &self.settings.allow {
            if is_rule_matched(&parse_rule(rule_str), tool_name, input) {
                return Ok(PermissionDecision::Allow);
            }
        }

        {
            let skill_rules = self.skill_allow_rules.read().unwrap();
            for rule_str in skill_rules.iter() {
                if is_rule_matched(&parse_rule(rule_str), tool_name, input) {
                    return Ok(PermissionDecision::Allow);
                }
            }
        }
        self.interactive.validate(tool_name, input).await
    }
}
