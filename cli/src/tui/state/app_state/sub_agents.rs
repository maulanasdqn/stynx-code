use super::AppState;
use crate::tui::state::ToolUseStatus;

const MAX_QUEUE: usize = 8;

#[derive(Clone)]
pub struct SubAgentState {
    pub label: String,
    pub current: String,
    pub queue: Vec<String>,
    pub step: usize,
}

impl SubAgentState {
    pub fn new(label: String, summary: String) -> Self {
        Self { label, current: summary.clone(), queue: vec![summary], step: 1 }
    }

    pub fn push(&mut self, summary: String) {
        self.step += 1;
        self.current = summary.clone();
        self.queue.push(summary);
        if self.queue.len() > MAX_QUEUE {
            self.queue.remove(0);
        }
    }

    pub fn display_lines(&self) -> usize {
        1 + self.queue.len().min(5)
    }
}

impl AppState {
    pub(super) fn update_sub_agent(&mut self, label: String, summary: String) {
        match self.sub_agents.iter_mut().find(|a| a.label == label) {
            Some(a) => a.push(summary.clone()),
            None => self.sub_agents.push(SubAgentState::new(label.clone(), summary.clone())),
        }
        if let Some(m) = self.conversation.messages.last_mut() {
            if let Some(t) = m.tool_uses.iter_mut().rev()
                .find(|t| t.status == ToolUseStatus::Running
                    && (t.name == "agent" || t.name == "explore"
                        || t.name.starts_with("delegate_to_")))
            {
                t.sub_progress.push(format!("{label}: {summary}"));
                if t.sub_progress.len() > 50 {
                    let drop = t.sub_progress.len() - 50;
                    t.sub_progress.drain(0..drop);
                }
            }
        }
    }

    pub(super) fn remove_sub_agent(&mut self, label: String) {
        let last = self
            .sub_agents
            .iter()
            .find(|a| a.label == label)
            .map(|a| a.current.clone())
            .filter(|s| !s.trim().is_empty());
        self.sub_agents.retain(|a| a.label != label);
        let message = match last {
            Some(s) => format!("{label} done\n{s}"),
            None => format!("{label} done"),
        };
        self.toasts.show_success(message);
    }
}
