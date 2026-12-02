mod link;
mod open;
mod selection;
mod terminals;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use gpui_kit::{Context, Entity, EventEmitter, Subscription, Task};
use stynx_agent::host::AgentEvent;
use stynx_remote::{
    AgentSummary, MachineEvent, MachineEvents, MachineLink, MachineTarget, TerminalSummary, WorkspaceSummary,
};

use crate::runtime;
use crate::state::chat::{ChatEvent, ChatState};
use link::{LinkFailure, Retry, open_link};

pub use selection::MachineChoice;
pub use terminals::TerminalTarget;

pub enum RemoteEvent {
    FilesChanged { machine: String, workspace: String, paths: Vec<String> },
}

pub enum LinkState {
    Connecting,
    Connected(Arc<MachineLink>),
    Failed(String),
    Outdated(String),
}

struct MachineEntry {
    state: LinkState,
    agents: Vec<AgentSummary>,
    workspaces: Vec<WorkspaceSummary>,
    terminals: Vec<TerminalSummary>,
    _pump: Option<Task<()>>,
}

impl MachineEntry {
    fn build(state: LinkState) -> Self {
        Self { state, agents: Vec::new(), workspaces: Vec::new(), terminals: Vec::new(), _pump: None }
    }
}

struct OpenAgent {
    machine: String,
    agent_id: String,
    sequence: Option<u64>,
    pending: Vec<(u64, AgentEvent)>,
}

struct AgentFrame<'a> {
    machine: &'a str,
    agent_id: &'a str,
    sequence: u64,
    event: AgentEvent,
}

struct Connected {
    link: Arc<MachineLink>,
    events: MachineEvents,
    agents: Vec<AgentSummary>,
    workspaces: Vec<WorkspaceSummary>,
    terminals: Vec<TerminalSummary>,
}

pub struct RemoteState {
    chat: Entity<ChatState>,
    machines: BTreeMap<String, MachineEntry>,
    open: Option<OpenAgent>,
    selected: MachineChoice,
    selected_workspaces: HashMap<String, String>,
    retries: HashMap<String, Retry>,
    _subscription: Subscription,
}

impl EventEmitter<RemoteEvent> for RemoteState {}

impl RemoteState {
    pub fn new(chat: Entity<ChatState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&chat, |remote, _, event, cx| {
            if let ChatEvent::RemoteAgentStarted { machine, agent } = event {
                remote.open_agent(machine.clone(), agent.clone(), cx);
            }
        });
        Self {
            chat,
            machines: BTreeMap::new(),
            open: None,
            selected: MachineChoice::Local,
            selected_workspaces: HashMap::new(),
            retries: HashMap::new(),
            _subscription: subscription,
        }
    }

    pub fn find_link_state(&self, machine: &str) -> Option<&LinkState> {
        self.machines.get(machine).map(|entry| &entry.state)
    }

    fn find_link(&self, machine: &str) -> Option<Arc<MachineLink>> {
        match self.find_link_state(machine) {
            Some(LinkState::Connected(link)) => Some(link.clone()),
            _ => None,
        }
    }

    pub fn list_agents(&self, machine: &str) -> &[AgentSummary] {
        self.machines.get(machine).map_or(&[], |entry| entry.agents.as_slice())
    }

    pub fn list_workspaces(&self, machine: &str) -> &[WorkspaceSummary] {
        self.machines.get(machine).map_or(&[], |entry| entry.workspaces.as_slice())
    }

    pub fn connect(&mut self, machine: String, cx: &mut Context<Self>) {
        let is_busy = matches!(
            self.find_link_state(&machine),
            Some(LinkState::Connecting | LinkState::Connected(_))
        );
        if is_busy {
            return;
        }
        self.machines.insert(machine.clone(), MachineEntry::build(LinkState::Connecting));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let target = MachineTarget::Ssh { host: machine.clone() };
            let result = runtime::run(async move { Ok(open_link(target).await) }).await;
            let result = result.map_err(LinkFailure::from_message).and_then(|result| result);
            this.update(cx, |remote, cx| remote.finish_connect(machine, result, cx)).ok();
        })
        .detach();
    }

    fn finish_connect(
        &mut self,
        machine: String,
        result: Result<Connected, LinkFailure>,
        cx: &mut Context<Self>,
    ) {
        let can_retry = result.as_ref().err().is_some_and(|failure| failure.can_retry);
        let entry = match result {
            Ok(connected) => MachineEntry {
                _pump: Some(start_event_pump(machine.clone(), connected.events, cx)),
                state: LinkState::Connected(connected.link),
                agents: connected.agents,
                workspaces: connected.workspaces,
                terminals: connected.terminals,
            },
            Err(failure) => MachineEntry::build(failure.into_link_state()),
        };
        let is_connected = matches!(entry.state, LinkState::Connected(_));
        self.machines.insert(machine.clone(), entry);
        if is_connected {
            self.retries.remove(&machine);
            self.restore_selection(&machine, cx);
        } else if can_retry {
            self.schedule_retry(&machine, cx);
        }
        cx.notify();
    }

    fn apply_machine_event(&mut self, machine: &str, event: MachineEvent, cx: &mut Context<Self>) {
        let Some(entry) = self.machines.get_mut(machine) else { return };
        match event {
            MachineEvent::AgentsChanged { agents } => entry.agents = agents,
            MachineEvent::TerminalsChanged { terminals } => entry.terminals = terminals,
            MachineEvent::WorkspacesChanged { workspaces } => {
                entry.workspaces = workspaces;
                self.open_first_workspace(machine, cx);
            }
            MachineEvent::FilesChanged { workspace, paths } => {
                cx.emit(RemoteEvent::FilesChanged { machine: machine.to_string(), workspace, paths });
                return;
            }
            MachineEvent::Agent { agent_id, sequence, event } => {
                let frame = AgentFrame { machine, agent_id: &agent_id, sequence, event };
                self.apply_agent_event(frame, cx);
                return;
            }
            MachineEvent::Disconnected { reason } => {
                let message =
                    if reason.is_empty() { "The connection closed.".to_string() } else { reason };
                *entry = MachineEntry::build(LinkState::Failed(message));
                self.schedule_retry(machine, cx);
            }
        }
        cx.notify();
    }
}

fn start_event_pump(
    machine: String,
    mut events: MachineEvents,
    cx: &mut Context<RemoteState>,
) -> Task<()> {
    cx.spawn(async move |this, cx| {
        while let Some(event) = events.recv().await {
            let is_alive = this
                .update(cx, |remote, cx| remote.apply_machine_event(&machine, event, cx))
                .is_ok();
            if !is_alive {
                break;
            }
        }
    })
}
