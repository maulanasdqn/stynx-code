mod branches;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use stynx_agent::host::AgentEvent;
use tokio::sync::{Notify, broadcast, mpsc};

use super::agent_process::spawn_agent_process;
use super::folders::resolve_workspace;
use super::history::{append_history, find_next_state, remove_request};
use super::terminals::TerminalHost;
use super::workspaces::WorkspaceList;
use branches::WorkspaceStatus;
use crate::git::load_branch;
use crate::protocol::{AgentCommand, AgentRequest, AgentState, AgentSummary, HostOutput, ServerFrame};

const FRAME_CAPACITY: usize = 4096;
const TITLE_LENGTH: usize = 60;

struct HostedAgent {
    summary: AgentSummary,
    history: Vec<AgentEvent>,
    sequence: u64,
    commands: mpsc::UnboundedSender<AgentCommand>,
}

pub(super) struct AgentRegistry {
    agents: Mutex<BTreeMap<String, HostedAgent>>,
    frames: broadcast::Sender<ServerFrame>,
    next_id: AtomicU64,
    workspaces: WorkspaceList,
    status: WorkspaceStatus,
    pub terminals: Arc<TerminalHost>,
    pub shutdown: Notify,
}

impl AgentRegistry {
    pub fn new(stynx_dir: Option<std::path::PathBuf>) -> Self {
        let (frames, _) = broadcast::channel(FRAME_CAPACITY);
        let workspaces = WorkspaceList::load(stynx_dir);
        let next_id = AtomicU64::new(1);
        let terminals = Arc::new(TerminalHost::new(frames.clone()));
        let status = WorkspaceStatus::new(frames.clone());
        Self { agents: Mutex::default(), frames, next_id, workspaces, status, terminals, shutdown: Notify::new() }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ServerFrame> {
        self.frames.subscribe()
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, HostedAgent>> {
        self.agents.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn list_agents(&self) -> Vec<AgentSummary> {
        self.lock().values().map(|agent| agent.summary.clone()).collect()
    }

    fn announce(&self) {
        let _ = self.frames.send(ServerFrame::AgentsChanged { agents: self.list_agents() });
    }

    pub fn start_agent(self: &Arc<Self>, workspace: &str, provider: Option<String>) -> Result<AgentSummary, String> {
        let path = resolve_workspace(workspace)?;
        self.add_workspace(&path.display().to_string())?;
        let process = spawn_agent_process(&path, provider.as_deref()).map_err(|err| err.to_string())?;
        let id = format!("agent-{}", self.next_id.fetch_add(1, Ordering::Relaxed));
        let summary = AgentSummary {
            id: id.clone(),
            workspace: path.display().to_string(),
            title: String::new(),
            state: AgentState::Starting,
            provider: provider.unwrap_or_default(),
            model: String::new(),
            branch: load_branch(&path),
            error: None,
        };
        let agent = HostedAgent { summary: summary.clone(), history: Vec::new(), sequence: 0, commands: process.commands };
        self.lock().insert(id.clone(), agent);
        self.announce();
        let registry = Arc::clone(self);
        tokio::spawn(async move {
            let mut outputs = process.outputs;
            while let Some(output) = outputs.recv().await {
                registry.apply_output(&id, output);
            }
            registry.update_summary(&id, |summary| summary.state = AgentState::Stopped);
        });
        Ok(summary)
    }

    fn apply_output(self: &Arc<Self>, id: &str, output: HostOutput) {
        match output {
            HostOutput::Ready { provider, model } => self.update_summary(id, |summary| {
                summary.provider = provider;
                summary.model = model;
                summary.state = AgentState::Idle;
            }),
            HostOutput::Failed { message } => self.update_summary(id, |summary| {
                summary.state = AgentState::Stopped;
                summary.error = Some(message);
            }),
            HostOutput::Event { event } => self.record_event(id, event),
        }
    }

    fn update_summary(&self, id: &str, edit: impl FnOnce(&mut AgentSummary)) {
        if let Some(agent) = self.lock().get_mut(id) {
            edit(&mut agent.summary);
        }
        self.announce();
    }

    fn record_event(self: &Arc<Self>, id: &str, event: AgentEvent) {
        let next_state = find_next_state(&event);
        let (frame, is_changed) = {
            let mut agents = self.lock();
            let Some(agent) = agents.get_mut(id) else { return };
            agent.sequence += 1;
            append_history(&mut agent.history, event.clone());
            let is_changed = next_state.is_some_and(|state| state != agent.summary.state);
            if let Some(state) = next_state {
                agent.summary.state = state;
            }
            (ServerFrame::AgentEvent { agent_id: id.to_string(), sequence: agent.sequence, event }, is_changed)
        };
        let _ = self.frames.send(frame);
        if is_changed {
            self.announce();
        }
        if next_state == Some(AgentState::Idle) {
            self.refresh_agent_branches();
        }
    }

    pub fn send_prompt(self: &Arc<Self>, id: &str, text: String) -> Result<(), String> {
        self.send_command(id, AgentCommand::Prompt { text: text.clone() })?;
        if let Some(agent) = self.lock().get_mut(id)
            && agent.summary.title.is_empty()
        {
            agent.summary.title = text.lines().next().unwrap_or_default().chars().take(TITLE_LENGTH).collect();
        }
        self.record_event(id, AgentEvent::UserPrompt { text });
        Ok(())
    }

    pub fn watch(&self, id: &str) -> Result<(Vec<AgentEvent>, u64), String> {
        let agents = self.lock();
        let agent = agents.get(id).ok_or_else(|| format_missing(id))?;
        Ok((agent.history.clone(), agent.sequence))
    }

    pub fn answer_request(&self, request: &AgentRequest, command: AgentCommand) -> Result<(), String> {
        let id = request.agent_id.as_str();
        self.send_command(id, command)?;
        if let Some(agent) = self.lock().get_mut(id) {
            remove_request(&mut agent.history, request.request_id);
        }
        self.update_summary(id, |summary| summary.state = AgentState::Working);
        Ok(())
    }

    pub fn send_command(&self, id: &str, command: AgentCommand) -> Result<(), String> {
        let agents = self.lock();
        let agent = agents.get(id).ok_or_else(|| format_missing(id))?;
        agent.commands.send(command).map_err(|_| format!("The agent {id} stopped. Start a new agent."))
    }

    pub fn close_agent(&self, id: &str) -> Result<(), String> {
        self.lock().remove(id).ok_or_else(|| format_missing(id))?;
        self.announce();
        Ok(())
    }

    pub fn close_all(&self) {
        self.lock().clear();
    }
}

fn format_missing(id: &str) -> String {
    format!("No agent has the id {id}. List the agents, then try again.")
}
