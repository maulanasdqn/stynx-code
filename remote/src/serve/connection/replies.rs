use std::sync::Arc;

use super::super::registry::AgentRegistry;
use crate::platform::Platform;
use crate::protocol::{AgentCommand, AgentRequest, MachineHello, PROTOCOL_VERSION, Reply, Request};
use crate::status::STYNX_VERSION;
use crate::terminal::TerminalSize;

fn build_failure(message: String) -> Reply {
    Reply::Failed { message }
}

pub(super) fn build_reply(registry: &Arc<AgentRegistry>, request: Request) -> Reply {
    match request {
        Request::Hello => Reply::Hello { hello: build_hello() },
        Request::ListAgents => Reply::Agents { agents: registry.list_agents() },
        Request::ListWorkspaces => Reply::Workspaces { workspaces: registry.list_workspaces() },
        Request::AddWorkspace { path } => registry
            .add_workspace(&path)
            .map_or_else(build_failure, |workspaces| Reply::Workspaces { workspaces }),
        Request::RemoveWorkspace { path } => Reply::Workspaces { workspaces: registry.remove_workspace(&path) },
        Request::StartAgent { workspace, provider } => registry
            .start_agent(&workspace, provider)
            .map_or_else(build_failure, |agent| Reply::Started { agent }),
        Request::ListTerminals => Reply::Terminals { terminals: registry.terminals.list_terminals() },
        Request::OpenTerminal { workspace, columns, lines } => registry
            .terminals
            .open_terminal(&workspace, TerminalSize { columns, lines })
            .map_or_else(build_failure, |terminal| Reply::TerminalOpened { terminal }),
        request => apply_request(registry, request).map_or_else(build_failure, |()| Reply::Done),
    }
}

fn apply_request(registry: &Arc<AgentRegistry>, request: Request) -> Result<(), String> {
    match request {
        Request::SendPrompt { agent_id, text } => registry.send_prompt(&agent_id, text),
        Request::AnswerPermission { agent_id, request_id, answer } => {
            let request = AgentRequest { agent_id, request_id };
            registry.answer_request(&request, AgentCommand::AnswerPermission { request_id, answer })
        }
        Request::AnswerQuestion { agent_id, request_id, answer } => {
            let request = AgentRequest { agent_id, request_id };
            registry.answer_request(&request, AgentCommand::AnswerQuestion { request_id, answer })
        }
        Request::StopTurn { agent_id } => registry.send_command(&agent_id, AgentCommand::Stop),
        Request::CloseAgent { agent_id } => registry.close_agent(&agent_id),
        Request::CloseTerminal { terminal_id } => registry.terminals.close_terminal(terminal_id),
        Request::Shutdown => {
            registry.shutdown.notify_one();
            Ok(())
        }
        _ => Ok(()),
    }
}

fn build_hello() -> MachineHello {
    let host_name = std::process::Command::new("uname")
        .arg("-n")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default();
    let platform = Platform::find_local().map_or("unknown", Platform::label).to_string();
    MachineHello { version: STYNX_VERSION.to_string(), protocol: PROTOCOL_VERSION, host_name, platform }
}
