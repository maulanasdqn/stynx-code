mod workspace_requests;

use base64::Engine as _;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use stynx_agent::host::AgentEvent;
use stynx_agent::permission::PromptChoice;
use tokio::io::{AsyncBufRead, AsyncBufReadExt as _, AsyncWrite, AsyncWriteExt as _};

use crate::git::{GitDiff, GitStatus};
use crate::workspace::{FileContent, FileNode, SaveResult, SearchResult};
pub use workspace_requests::WorkspaceRequest;

pub const PROTOCOL_VERSION: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionAnswer {
    AllowOnce,
    AllowAlways,
    Deny,
}

impl PermissionAnswer {
    pub fn from_prompt_choice(choice: PromptChoice) -> Self {
        match choice {
            PromptChoice::AllowOnce => Self::AllowOnce,
            PromptChoice::AllowAlways => Self::AllowAlways,
            PromptChoice::Deny => Self::Deny,
        }
    }

    pub fn to_prompt_choice(self) -> PromptChoice {
        match self {
            Self::AllowOnce => PromptChoice::AllowOnce,
            Self::AllowAlways => PromptChoice::AllowAlways,
            Self::Deny => PromptChoice::Deny,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    Starting,
    Idle,
    Working,
    Waiting,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentSummary {
    pub id: String,
    pub workspace: String,
    pub title: String,
    pub state: AgentState,
    pub provider: String,
    pub model: String,
    pub branch: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalSummary {
    pub id: u32,
    pub workspace: String,
    pub shell: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRequest {
    pub agent_id: String,
    pub request_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineHello {
    pub version: String,
    #[serde(default)]
    pub protocol: u32,
    pub host_name: String,
    pub platform: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum Request {
    Hello,
    ListAgents,
    ListWorkspaces,
    AddWorkspace { path: String },
    RemoveWorkspace { path: String },
    StartAgent { workspace: String, provider: Option<String> },
    SendPrompt { agent_id: String, text: String },
    WatchAgent { agent_id: String },
    AnswerPermission { agent_id: String, request_id: u64, answer: PermissionAnswer },
    AnswerQuestion { agent_id: String, request_id: u64, answer: Option<String> },
    StopTurn { agent_id: String },
    CloseAgent { agent_id: String },
    ListTerminals,
    OpenTerminal { workspace: String, columns: u16, lines: u16 },
    WatchTerminal { terminal_id: u32 },
    UnwatchTerminal { terminal_id: u32 },
    WriteTerminal { terminal_id: u32, bytes: String },
    ResizeTerminal { terminal_id: u32, columns: u16, lines: u16 },
    CloseTerminal { terminal_id: u32 },
    Workspace { workspace: String, request: WorkspaceRequest },
    WatchFiles { workspace: String },
    UnwatchFiles { workspace: String },
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestFrame {
    pub id: u64,
    pub request: Request,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reply {
    Hello { hello: MachineHello },
    Agents { agents: Vec<AgentSummary> },
    Workspaces { workspaces: Vec<String> },
    Started { agent: AgentSummary },
    History { events: Vec<AgentEvent>, sequence: u64 },
    Terminals { terminals: Vec<TerminalSummary> },
    TerminalOpened { terminal: TerminalSummary },
    Entries { entries: Vec<FileNode> },
    File { file: FileContent },
    Saved { result: SaveResult },
    Files { files: Vec<String> },
    Found { result: SearchResult },
    GitStatus { status: GitStatus },
    GitDiff { diff: GitDiff },
    Done,
    Failed { message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ServerFrame {
    Reply { id: u64, reply: Reply },
    AgentsChanged { agents: Vec<AgentSummary> },
    WorkspacesChanged { workspaces: Vec<String> },
    AgentEvent { agent_id: String, sequence: u64, event: AgentEvent },
    TerminalsChanged { terminals: Vec<TerminalSummary> },
    TerminalOutput { terminal_id: u32, bytes: String },
    TerminalExited { terminal_id: u32 },
    FilesChanged { workspace: String, paths: Vec<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum AgentCommand {
    Prompt { text: String },
    Stop,
    AnswerPermission { request_id: u64, answer: PermissionAnswer },
    AnswerQuestion { request_id: u64, answer: Option<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "output", rename_all = "snake_case")]
pub enum HostOutput {
    Ready { provider: String, model: String },
    Event { event: AgentEvent },
    Failed { message: String },
}

pub fn encode_bytes(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub fn decode_bytes(text: &str) -> Result<Vec<u8>, base64::DecodeError> {
    base64::engine::general_purpose::STANDARD.decode(text)
}

pub async fn write_frame<T: Serialize>(writer: &mut (impl AsyncWrite + Unpin), frame: &T) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(frame).map_err(std::io::Error::other)?;
    line.push(b'\n');
    writer.write_all(&line).await?;
    writer.flush().await
}

pub async fn read_frame<T: DeserializeOwned>(reader: &mut (impl AsyncBufRead + Unpin)) -> std::io::Result<Option<T>> {
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).await? == 0 {
            return Ok(None);
        }
        if line.trim().is_empty() {
            continue;
        }
        return serde_json::from_str(&line).map(Some).map_err(std::io::Error::other);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frames_round_trip_as_json_lines() {
        let frame = ServerFrame::AgentEvent {
            agent_id: "a1".into(),
            sequence: 4,
            event: AgentEvent::PermissionRequest { id: 2, tool_name: "bash".into(), description: "ls".into() },
        };
        let text = serde_json::to_string(&frame).expect("the frame serializes");
        assert!(text.contains(r#""kind":"agent_event""#));
        let parsed: ServerFrame = serde_json::from_str(&text).expect("the frame parses");
        assert!(matches!(parsed, ServerFrame::AgentEvent { sequence: 4, .. }));
        let request: RequestFrame = serde_json::from_str(r#"{"id":1,"request":{"method":"list_agents"}}"#).expect("the request parses");
        assert!(matches!(request.request, Request::ListAgents));
    }
}
