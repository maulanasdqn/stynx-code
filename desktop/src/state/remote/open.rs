use gpui_kit::Context;
use stynx_agent::host::AgentEvent;
use stynx_remote::AgentSummary;

use super::{AgentFrame, OpenAgent, RemoteState};
use crate::runtime;
use crate::state::chat::RemoteAgent;

type WatchResult = Result<(Vec<AgentEvent>, u64), String>;

impl RemoteState {
    pub fn is_open(&self, machine: &str, agent_id: &str) -> bool {
        self.open.as_ref().is_some_and(|open| open.machine == machine && open.agent_id == agent_id)
    }

    fn find_open_mut(&mut self, machine: &str, agent_id: &str) -> Option<&mut OpenAgent> {
        self.open.as_mut().filter(|open| open.machine == machine && open.agent_id == agent_id)
    }

    pub(super) fn apply_agent_event(&mut self, frame: AgentFrame, cx: &mut Context<Self>) {
        let AgentFrame { machine, agent_id, sequence, event } = frame;
        let Some(open) = self.find_open_mut(machine, agent_id) else { return };
        match open.sequence {
            None => open.pending.push((sequence, event)),
            Some(mark) if sequence <= mark => {}
            Some(_) => {
                open.sequence = Some(sequence);
                self.chat.update(cx, |chat, cx| {
                    chat.apply_remote_event(event, cx);
                    cx.notify();
                });
            }
        }
    }

    pub fn open_agent(&mut self, machine: String, agent: AgentSummary, cx: &mut Context<Self>) {
        let Some(link) = self.find_link(&machine) else { return };
        self.selected_workspaces.insert(machine.clone(), agent.workspace.clone());
        self.open = Some(OpenAgent {
            machine: machine.clone(),
            agent_id: agent.id.clone(),
            sequence: None,
            pending: Vec::new(),
        });
        cx.notify();
        let agent_id = agent.id.clone();
        let remote_agent =
            RemoteAgent { machine, agent_id: Some(agent.id), workspace: agent.workspace, link };
        let link = remote_agent.link.clone();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move {
                link.watch_agent(agent_id).await.map_err(|err| err.to_string())
            })
            .await;
            this.update(cx, |remote, cx| remote.finish_open(remote_agent, result, cx)).ok();
        })
        .detach();
    }

    fn finish_open(&mut self, agent: RemoteAgent, result: WatchResult, cx: &mut Context<Self>) {
        let agent_id = agent.agent_id.clone().unwrap_or_default();
        let Some(open) = self.find_open_mut(&agent.machine, &agent_id) else { return };
        let (history, mark) = match result {
            Ok(watched) => watched,
            Err(message) => {
                self.open = None;
                self.chat.update(cx, |chat, cx| chat.show_error(message, cx));
                cx.notify();
                return;
            }
        };
        let pending = std::mem::take(&mut open.pending);
        let latest = pending.iter().map(|(sequence, _)| *sequence).fold(mark, u64::max);
        open.sequence = Some(latest);
        let newer = pending.into_iter().filter(|(sequence, _)| *sequence > mark);
        let events: Vec<_> = history.into_iter().chain(newer.map(|(_, event)| event)).collect();
        self.chat.update(cx, |chat, cx| chat.open_remote(agent, events, cx));
        cx.notify();
    }

    pub(super) fn open_draft(&mut self, machine: &str, workspace: String, cx: &mut Context<Self>) {
        let Some(link) = self.find_link(machine) else { return };
        self.open = None;
        let draft = RemoteAgent { machine: machine.to_string(), agent_id: None, workspace, link };
        self.chat.update(cx, |chat, cx| chat.open_remote(draft, Vec::new(), cx));
        cx.notify();
    }

    pub(super) fn close_agent_view(&mut self, cx: &mut Context<Self>) {
        self.open = None;
        self.chat.update(cx, |chat, cx| chat.close_remote(cx));
        cx.notify();
    }

    pub fn close_agent(&mut self, machine: &str, agent_id: String, cx: &mut Context<Self>) {
        let Some(link) = self.find_link(machine) else { return };
        if self.is_open(machine, &agent_id) {
            let workspace = self.selected_workspaces.get(machine).cloned().unwrap_or_default();
            self.open_draft(machine, workspace, cx);
        }
        let chat = self.chat.clone();
        cx.spawn(async move |_, cx| {
            let result = runtime::run(async move {
                link.close_agent(agent_id).await.map_err(|err| err.to_string())
            })
            .await;
            if let Err(message) = result {
                chat.update(cx, |chat, cx| chat.show_error(message, cx));
            }
        })
        .detach();
    }
}
