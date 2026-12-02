use serde::{Deserialize, Serialize};
use stynx_core::EngineEvent;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AgentEvent {
    UserPrompt { text: String },
    TextDelta { text: String },
    ThinkingDelta { text: String },
    ToolStart { name: String, id: String },
    ToolInput { json_chunk: String },
    ToolOutput { name: String, chunk: String },
    ToolResult { name: String, output: String, is_error: bool },
    Usage { input_tokens: u64, output_tokens: u64 },
    TurnComplete,
    Compacted { original_turns: u32 },
    ModeChanged { mode: String },
    HookOutput { source: String, output: String },
    SubAgentProgress { label: String, summary: String },
    SubAgentDone { label: String },
    RetryNotice { attempt: u32, max_attempts: u32, delay_ms: u64, message: String },
    Error { message: String },
    PermissionRequest { id: u64, tool_name: String, description: String },
    AskUserRequest { id: u64, question: String },
    WorkspaceMessageRequest { id: u64, target: String, task: String },
    Idle,
}

impl From<EngineEvent> for AgentEvent {
    fn from(event: EngineEvent) -> Self {
        match event {
            EngineEvent::TextDelta(text) => AgentEvent::TextDelta { text },
            EngineEvent::ThinkingDelta(text) => AgentEvent::ThinkingDelta { text },
            EngineEvent::ToolStart { name, id } => AgentEvent::ToolStart { name, id },
            EngineEvent::ToolInput { json_chunk } => AgentEvent::ToolInput { json_chunk },
            EngineEvent::ToolOutput { name, chunk } => AgentEvent::ToolOutput { name, chunk },
            EngineEvent::ToolResult { name, output, is_error } => {
                AgentEvent::ToolResult { name, output, is_error }
            }
            EngineEvent::Usage { input_tokens, output_tokens } => {
                AgentEvent::Usage { input_tokens, output_tokens }
            }
            EngineEvent::TurnComplete => AgentEvent::TurnComplete,
            EngineEvent::Compacted { original_turns } => {
                AgentEvent::Compacted { original_turns: original_turns as u32 }
            }
            EngineEvent::ModeChanged { mode } => AgentEvent::ModeChanged { mode: mode.to_string() },
            EngineEvent::HookOutput { source, output } => AgentEvent::HookOutput { source, output },
            EngineEvent::SubAgentProgress { label, summary } => {
                AgentEvent::SubAgentProgress { label, summary }
            }
            EngineEvent::SubAgentDone { label } => AgentEvent::SubAgentDone { label },
            EngineEvent::RetryNotice { attempt, max_attempts, delay_ms, message } => {
                AgentEvent::RetryNotice { attempt, max_attempts, delay_ms, message }
            }
            EngineEvent::Error(message) => AgentEvent::Error { message },
        }
    }
}
