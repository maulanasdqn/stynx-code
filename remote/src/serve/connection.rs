use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::io::{AsyncBufReadExt as _, BufReader};
use tokio::net::UnixStream;
use tokio::net::unix::OwnedWriteHalf;
use tokio::sync::{broadcast, mpsc};

use super::registry::AgentRegistry;
use crate::platform::Platform;
use crate::protocol::{
    AgentCommand, AgentRequest, MachineHello, PROTOCOL_VERSION, Reply, Request, RequestFrame, ServerFrame,
    write_frame,
};
use crate::status::STYNX_VERSION;

type Watches = Arc<Mutex<HashMap<String, u64>>>;
type FrameSender = mpsc::UnboundedSender<ServerFrame>;

struct Connection {
    registry: Arc<AgentRegistry>,
    watches: Watches,
    frames: FrameSender,
}

pub(super) async fn run_connection(stream: UnixStream, registry: Arc<AgentRegistry>) {
    let (read_half, write_half) = stream.into_split();
    let (frames, frame_receiver) = mpsc::unbounded_channel();
    let writer = tokio::spawn(write_frames(write_half, frame_receiver));
    let connection = Connection { registry, watches: Watches::default(), frames };
    let forwarder = tokio::spawn(forward_frames(
        connection.registry.subscribe(),
        connection.frames.clone(),
        connection.watches.clone(),
    ));
    let mut lines = BufReader::new(read_half).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        match serde_json::from_str::<RequestFrame>(&line) {
            Ok(frame) => connection.answer_frame(frame),
            Err(err) => connection.reject_line(&line, &err),
        }
    }
    forwarder.abort();
    drop(connection);
    let _ = writer.await;
}

impl Connection {
    fn answer_frame(&self, frame: RequestFrame) {
        if let Request::WatchAgent { agent_id } = &frame.request {
            self.start_watch(frame.id, agent_id);
            return;
        }
        let reply = build_reply(&self.registry, frame.request);
        let _ = self.frames.send(ServerFrame::Reply { id: frame.id, reply });
    }

    fn reject_line(&self, line: &str, err: &serde_json::Error) {
        let value: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
        let Some(id) = value.get("id").and_then(serde_json::Value::as_u64) else { return };
        let message = format!("The daemon could not read the request: {err}. Update stynx on this machine.");
        let _ = self.frames.send(ServerFrame::Reply { id, reply: Reply::Failed { message } });
    }

    fn start_watch(&self, id: u64, agent_id: &str) {
        let mut watched = self.watches.lock().unwrap_or_else(PoisonError::into_inner);
        let reply = match self.registry.watch(agent_id) {
            Ok((events, sequence)) => {
                watched.insert(agent_id.to_string(), sequence);
                Reply::History { events, sequence }
            }
            Err(message) => Reply::Failed { message },
        };
        let _ = self.frames.send(ServerFrame::Reply { id, reply });
    }
}

async fn write_frames(mut writer: OwnedWriteHalf, mut frames: mpsc::UnboundedReceiver<ServerFrame>) {
    while let Some(frame) = frames.recv().await {
        if write_frame(&mut writer, &frame).await.is_err() {
            break;
        }
    }
}

async fn forward_frames(mut source: broadcast::Receiver<ServerFrame>, frames: FrameSender, watches: Watches) {
    loop {
        let frame = match source.recv().await {
            Ok(frame) => frame,
            Err(broadcast::error::RecvError::Lagged(skipped)) => {
                tracing::warn!("Skipped {skipped} frames for a slow client.");
                continue;
            }
            Err(broadcast::error::RecvError::Closed) => return,
        };
        if is_wanted(&frame, &watches) && frames.send(frame).is_err() {
            return;
        }
    }
}

fn is_wanted(frame: &ServerFrame, watches: &Watches) -> bool {
    let ServerFrame::AgentEvent { agent_id, sequence, .. } = frame else { return true };
    let watched = watches.lock().unwrap_or_else(PoisonError::into_inner);
    watched.get(agent_id).is_some_and(|mark| sequence > mark)
}

fn build_reply(registry: &Arc<AgentRegistry>, request: Request) -> Reply {
    match request {
        Request::Hello => Reply::Hello { hello: build_hello() },
        Request::ListAgents => Reply::Agents { agents: registry.list_agents() },
        Request::ListWorkspaces => Reply::Workspaces { workspaces: registry.list_workspaces() },
        Request::AddWorkspace { path } => registry
            .add_workspace(&path)
            .map_or_else(|message| Reply::Failed { message }, |workspaces| Reply::Workspaces { workspaces }),
        Request::RemoveWorkspace { path } => Reply::Workspaces { workspaces: registry.remove_workspace(&path) },
        Request::StartAgent { workspace, provider } => registry
            .start_agent(&workspace, provider)
            .map_or_else(|message| Reply::Failed { message }, |agent| Reply::Started { agent }),
        request => apply_request(registry, request).map_or_else(|message| Reply::Failed { message }, |()| Reply::Done),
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
