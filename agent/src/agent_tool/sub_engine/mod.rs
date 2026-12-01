use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use stynx_core::config::HooksConfig;
use crate::engine::{EngineEvent, QueryEngine, sub_agent_sink};
use stynx_core::errors::AppResult;
use stynx_core::{Conversation, Message, PermissionChecker, Role};
use stynx_tools::ToolRegistry;

mod action_summary;
mod activity_listener;
mod activity_report;

use activity_listener::ActivityListener;
use activity_report::build_report;

#[derive(Clone)]
pub(super) struct SubEngine {
    pub provider: Arc<dyn stynx_core::Provider>,
    pub registry: Arc<ToolRegistry>,
    pub permission: Arc<dyn PermissionChecker>,
    pub mode: Arc<AtomicU8>,
    pub hooks: HooksConfig,
}

#[derive(Default)]
struct Activity {
    text: String,
    actions: Vec<String>,
    current_tool: Option<(String, String)>,
    read_paths: Vec<String>,
    edited_paths: Vec<String>,
    written_paths: Vec<String>,
    bash_commands: Vec<String>,
    error_count: usize,
}

pub(super) type ActionReporter = Arc<dyn Fn(String) + Send + Sync>;

fn resolve_timeout() -> std::time::Duration {
    let secs = std::env::var("STYNX_SUBAGENT_TIMEOUT_SECS")
        .or_else(|_| std::env::var("INTERN_TIMEOUT_SECS"))
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(600);
    std::time::Duration::from_secs(secs)
}

impl SubEngine {
    pub(super) async fn run_bounded(
        &self,
        label: &str,
        system: &str,
        task: &str,
        reporter: Option<ActionReporter>,
    ) -> AppResult<String> {
        let dur = resolve_timeout();
        match tokio::time::timeout(dur, self.run(label, system, task, reporter)).await {
            Ok(r) => r,
            Err(_) => {
                tracing::warn!(sub_agent = %label, secs = dur.as_secs(), "sub-agent timed out");
                sub_agent_sink::send(EngineEvent::SubAgentDone { label: label.to_string() });
                Ok(format!(
                    "[TIMEOUT] sub-agent '{label}' did not finish in {}s — aborted. AUTO-RECOVER NOW (do not ask the user): retry with a narrower task, delegate to a different agent, or do the work inline yourself.",
                    dur.as_secs()
                ))
            }
        }
    }

    pub(super) async fn run(
        &self,
        label: &str,
        system: &str,
        task: &str,
        reporter: Option<ActionReporter>,
    ) -> AppResult<String> {
        let engine = self.build_engine();
        let conv = build_conversation(system, task);

        let activity = std::sync::Arc::new(std::sync::Mutex::new(Activity::default()));
        let listener = ActivityListener {
            activity: activity.clone(),
            label: label.to_string(),
            reporter,
        };
        engine
            .run(conv, move |event| listener.apply(event))
            .await?;

        sub_agent_sink::send(EngineEvent::SubAgentDone { label: label.to_string() });

        let act = activity.lock().unwrap();
        Ok(build_report(&act))
    }

    fn build_engine(&self) -> QueryEngine {
        let sub_registry = Arc::new(self.registry.copy_without(&["agent", "explore"]));
        QueryEngine::new(
            self.provider.clone(),
            sub_registry,
            self.permission.clone(),
            self.mode.clone(),
            self.hooks.clone(),
        )
    }
}

fn build_conversation(system: &str, task: &str) -> Conversation {
    let mut conv = Conversation {
        system: Some(system.to_string()),
        ..Default::default()
    };
    conv.push(Message { role: Role::User, content: vec![stynx_core::ContentBlock::Text { text: task.to_string() }] });
    conv
}
