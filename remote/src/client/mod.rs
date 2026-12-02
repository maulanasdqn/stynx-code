mod remote_workspace;
mod terminals;
mod transport;

use std::path::PathBuf;
use std::time::Duration;

use stynx_agent::host::AgentEvent;
use tokio::sync::mpsc;

use crate::error::{RemoteError, StynxBuild};
use crate::protocol::{
    AgentRequest, AgentSummary, MachineHello, PROTOCOL_VERSION, PermissionAnswer, Reply, Request, TerminalSummary,
    WorkspaceSummary,
};
use crate::status::STYNX_VERSION;
pub use remote_workspace::RemoteWorkspace;
pub use terminals::TerminalSink;
use transport::{Transport, open_transport};

const RESTART_DELAY: Duration = Duration::from_millis(600);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MachineTarget {
    Ssh { host: String },
    Local { binary: PathBuf },
}

impl MachineTarget {
    pub fn name(&self) -> String {
        match self {
            Self::Ssh { host } => host.clone(),
            Self::Local { .. } => "this computer".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum MachineEvent {
    AgentsChanged { agents: Vec<AgentSummary> },
    WorkspacesChanged { workspaces: Vec<WorkspaceSummary> },
    TerminalsChanged { terminals: Vec<TerminalSummary> },
    FilesChanged { workspace: String, paths: Vec<String> },
    Agent { agent_id: String, sequence: u64, event: AgentEvent },
    Disconnected { reason: String },
}

pub struct MachineLink {
    hello: MachineHello,
    transport: Transport,
}

pub type MachineEvents = mpsc::UnboundedReceiver<MachineEvent>;

pub async fn connect_machine(target: &MachineTarget) -> Result<(MachineLink, MachineEvents), RemoteError> {
    let (link, events) = open_link(target).await?;
    if link.is_current() {
        return Ok((link, events));
    }
    let _ = link.transport.send_request(Request::Shutdown).await;
    drop((link, events));
    tokio::time::sleep(RESTART_DELAY).await;
    let (link, events) = open_link(target).await?;
    if !link.is_current() {
        let found = StynxBuild { version: link.hello.version, protocol: link.hello.protocol };
        let expected = StynxBuild { version: STYNX_VERSION.to_string(), protocol: PROTOCOL_VERSION };
        return Err(RemoteError::OutdatedStynx { host: target.name(), found, expected });
    }
    Ok((link, events))
}

async fn open_link(target: &MachineTarget) -> Result<(MachineLink, MachineEvents), RemoteError> {
    let (transport, events) = open_transport(target)?;
    match transport.send_request(Request::Hello).await? {
        Reply::Hello { hello } => Ok((MachineLink { hello, transport }, events)),
        _ => Err(RemoteError::UnexpectedReply { host: target.name() }),
    }
}

impl MachineLink {
    pub fn hello(&self) -> &MachineHello {
        &self.hello
    }

    fn is_current(&self) -> bool {
        self.hello.version == STYNX_VERSION && self.hello.protocol == PROTOCOL_VERSION
    }

    pub async fn list_workspaces(&self) -> Result<Vec<WorkspaceSummary>, RemoteError> {
        self.send_workspace_request(Request::ListWorkspaces).await
    }

    pub async fn add_workspace(&self, path: String) -> Result<Vec<WorkspaceSummary>, RemoteError> {
        self.send_workspace_request(Request::AddWorkspace { path }).await
    }

    pub async fn remove_workspace(&self, path: String) -> Result<Vec<WorkspaceSummary>, RemoteError> {
        self.send_workspace_request(Request::RemoveWorkspace { path }).await
    }

    async fn send_workspace_request(&self, request: Request) -> Result<Vec<WorkspaceSummary>, RemoteError> {
        match self.transport.send_request(request).await? {
            Reply::Workspaces { workspaces } => Ok(workspaces),
            _ => Err(self.build_unexpected()),
        }
    }

    pub async fn list_agents(&self) -> Result<Vec<AgentSummary>, RemoteError> {
        match self.transport.send_request(Request::ListAgents).await? {
            Reply::Agents { agents } => Ok(agents),
            _ => Err(self.build_unexpected()),
        }
    }

    pub async fn start_agent(&self, workspace: String, provider: Option<String>) -> Result<AgentSummary, RemoteError> {
        match self.transport.send_request(Request::StartAgent { workspace, provider }).await? {
            Reply::Started { agent } => Ok(agent),
            _ => Err(self.build_unexpected()),
        }
    }

    pub async fn watch_agent(&self, agent_id: String) -> Result<(Vec<AgentEvent>, u64), RemoteError> {
        match self.transport.send_request(Request::WatchAgent { agent_id }).await? {
            Reply::History { events, sequence } => Ok((events, sequence)),
            _ => Err(self.build_unexpected()),
        }
    }

    pub async fn send_prompt(&self, agent_id: String, text: String) -> Result<(), RemoteError> {
        self.send_request(Request::SendPrompt { agent_id, text }).await
    }

    pub async fn answer_permission(&self, request: AgentRequest, answer: PermissionAnswer) -> Result<(), RemoteError> {
        let AgentRequest { agent_id, request_id } = request;
        self.send_request(Request::AnswerPermission { agent_id, request_id, answer }).await
    }

    pub async fn answer_question(&self, request: AgentRequest, answer: Option<String>) -> Result<(), RemoteError> {
        let AgentRequest { agent_id, request_id } = request;
        self.send_request(Request::AnswerQuestion { agent_id, request_id, answer }).await
    }

    pub async fn stop_turn(&self, agent_id: String) -> Result<(), RemoteError> {
        self.send_request(Request::StopTurn { agent_id }).await
    }

    pub async fn close_agent(&self, agent_id: String) -> Result<(), RemoteError> {
        self.send_request(Request::CloseAgent { agent_id }).await
    }

    async fn send_request(&self, request: Request) -> Result<(), RemoteError> {
        match self.transport.send_request(request).await? {
            Reply::Done => Ok(()),
            _ => Err(self.build_unexpected()),
        }
    }

    fn build_unexpected(&self) -> RemoteError {
        RemoteError::UnexpectedReply { host: self.hello.host_name.clone() }
    }
}
