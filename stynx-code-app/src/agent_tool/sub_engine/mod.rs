use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use stynx_code_config::HooksConfig;
use stynx_code_engine::{EngineEvent, QueryEngine, sub_agent_sink};
use stynx_code_errors::AppResult;
use stynx_code_types::{Conversation, Message, PermissionChecker, Role};
use stynx_code_tools::ToolRegistry;

mod action_summary;
mod activity_report;

use action_summary::summarize_action;
use activity_report::build_report;

#[derive(Clone)]
pub(super) struct SubEngine {
    pub provider: Arc<dyn stynx_code_types::Provider>,
    pub registry: Arc<ToolRegistry>,
    pub permission: Arc<dyn PermissionChecker>,
    pub mode: Arc<AtomicU8>,
    pub hooks: HooksConfig,
}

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

fn sub_agent_timeout() -> std::time::Duration {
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
        let dur = sub_agent_timeout();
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
        let sub_registry = Arc::new(self.registry.clone_excluding(&["agent", "explore"]));
        let engine = QueryEngine::new(
            self.provider.clone(),
            sub_registry,
            self.permission.clone(),
            self.mode.clone(),
            self.hooks.clone(),
        );
        let mut conv = Conversation {
            system: Some(system.to_string()),
            ..Default::default()
        };
        conv.push(Message { role: Role::User, content: vec![stynx_code_types::ContentBlock::Text { text: task.to_string() }] });

        let activity = std::sync::Arc::new(std::sync::Mutex::new(Activity {
            text: String::new(),
            actions: Vec::new(),
            current_tool: None,
            read_paths: Vec::new(),
            edited_paths: Vec::new(),
            written_paths: Vec::new(),
            bash_commands: Vec::new(),
            error_count: 0,
        }));
        let act_ref = activity.clone();
        let label_for_cb = label.to_string();
        engine
            .run(conv, move |event| {
                let mut a = act_ref.lock().unwrap();
                match event {
                    EngineEvent::TextDelta(text) => a.text.push_str(&text),
                    EngineEvent::ToolStart { name, .. } => {
                        sub_agent_sink::send(EngineEvent::SubAgentProgress {
                            label: label_for_cb.clone(),
                            summary: format!("{name}…"),
                        });
                        if let Some(r) = &reporter {
                            r(format!("{name}…"));
                        }
                        a.current_tool = Some((name, String::new()));
                    }
                    EngineEvent::ToolInput { json_chunk } => {
                        if let Some((_, buf)) = a.current_tool.as_mut() {
                            buf.push_str(&json_chunk);
                        }
                    }
                    EngineEvent::ToolResult { name, output, is_error } => {
                        let input = a
                            .current_tool
                            .take()
                            .filter(|(n, _)| n == &name)
                            .map(|(_, j)| j)
                            .unwrap_or_default();
                        let summary = summarize_action(&name, &input, &output, is_error);
                        sub_agent_sink::send(EngineEvent::SubAgentProgress {
                            label: label_for_cb.clone(),
                            summary: summary.clone(),
                        });
                        if let Some(r) = &reporter {
                            r(summary.clone());
                        }
                        a.actions.push(summary);
                        if !is_error {
                            let parsed: Option<serde_json::Value> = serde_json::from_str(&input).ok();
                            let path = parsed.as_ref()
                                .and_then(|v| v.get("file_path"))
                                .and_then(|v| v.as_str())
                                .map(str::to_string);
                            match name.as_str() {
                                "read" => if let Some(p) = path { a.read_paths.push(p); },
                                "file_edit" => if let Some(p) = path { a.edited_paths.push(p); },
                                "file_write" => if let Some(p) = path { a.written_paths.push(p); },
                                "bash" => {
                                    if let Some(cmd) = parsed.as_ref().and_then(|v| v.get("command")).and_then(|v| v.as_str()) {
                                        a.bash_commands.push(cmd.to_string());
                                    }
                                }
                                _ => {}
                            }
                        } else {
                            a.error_count += 1;
                        }
                    }
                    _ => {}
                }
            })
            .await?;

        sub_agent_sink::send(EngineEvent::SubAgentDone { label: label.to_string() });

        let act = activity.lock().unwrap();
        Ok(build_report(&act))
    }
}
