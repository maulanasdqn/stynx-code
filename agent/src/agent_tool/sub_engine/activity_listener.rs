use std::sync::{Arc, Mutex};

use crate::engine::{EngineEvent, sub_agent_sink};

use super::action_summary::summarize_action;
use super::{ActionReporter, Activity};

pub(super) struct ActivityListener {
    pub(super) activity: Arc<Mutex<Activity>>,
    pub(super) label: String,
    pub(super) reporter: Option<ActionReporter>,
}

struct ToolOutcome {
    name: String,
    output: String,
    is_error: bool,
}

impl ActivityListener {
    pub(super) fn apply(&self, event: EngineEvent) {
        let mut activity = self.activity.lock().unwrap();
        match event {
            EngineEvent::TextDelta(text) => activity.text.push_str(&text),
            EngineEvent::ToolStart { name, .. } => {
                self.send_progress(format!("{name}…"));
                activity.current_tool = Some((name, String::new()));
            }
            EngineEvent::ToolInput { json_chunk } => {
                if let Some((_, buf)) = activity.current_tool.as_mut() {
                    buf.push_str(&json_chunk);
                }
            }
            EngineEvent::ToolResult { name, output, is_error } => {
                self.finish_tool(&mut activity, ToolOutcome { name, output, is_error });
            }
            _ => {}
        }
    }

    fn send_progress(&self, summary: String) {
        sub_agent_sink::send(EngineEvent::SubAgentProgress {
            label: self.label.clone(),
            summary: summary.clone(),
        });
        if let Some(report) = &self.reporter {
            report(summary);
        }
    }

    fn finish_tool(&self, activity: &mut Activity, outcome: ToolOutcome) {
        let ToolOutcome { name, output, is_error } = outcome;
        let input = activity
            .current_tool
            .take()
            .filter(|(n, _)| n == &name)
            .map(|(_, j)| j)
            .unwrap_or_default();
        let summary = summarize_action(&name, &input, &output, is_error);
        self.send_progress(summary.clone());
        activity.actions.push(summary);
        if is_error {
            activity.error_count += 1;
            return;
        }
        push_touched_path(activity, &name, &input);
    }
}

fn push_touched_path(activity: &mut Activity, name: &str, input: &str) {
    let parsed: Option<serde_json::Value> = serde_json::from_str(input).ok();
    let path = parsed.as_ref()
        .and_then(|v| v.get("file_path"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    match name {
        "read" => if let Some(p) = path { activity.read_paths.push(p); },
        "file_edit" => if let Some(p) = path { activity.edited_paths.push(p); },
        "file_write" => if let Some(p) = path { activity.written_paths.push(p); },
        "bash" => {
            if let Some(cmd) = parsed.as_ref().and_then(|v| v.get("command")).and_then(|v| v.as_str()) {
                activity.bash_commands.push(cmd.to_string());
            }
        }
        _ => {}
    }
}
