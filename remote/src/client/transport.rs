use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt as _, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot};

use super::terminals::{Sinks, send_output, finish_all_terminals, finish_terminal};
use super::{MachineEvent, MachineTarget};
use crate::error::RemoteError;
use crate::protocol::{Reply, Request, RequestFrame, ServerFrame, read_frame, write_frame};
use crate::ssh::build_ssh_command;
use crate::status::REMOTE_BINARY_PATH;

const REPLY_TIMEOUT: Duration = Duration::from_secs(30);

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Reply>>>>;

pub(super) struct Transport {
    name: String,
    frames: mpsc::UnboundedSender<RequestFrame>,
    pending: Pending,
    next_id: AtomicU64,
    stderr_tail: Arc<Mutex<String>>,
    pub(super) sinks: Sinks,
    _child: Mutex<Child>,
}

struct ReaderParts {
    pending: Pending,
    events: mpsc::UnboundedSender<MachineEvent>,
    stderr_tail: Arc<Mutex<String>>,
    sinks: Sinks,
}

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn open_transport(target: &MachineTarget) -> Result<(Transport, mpsc::UnboundedReceiver<MachineEvent>), RemoteError> {
    let mut child = build_command(target).stdin(Stdio::piped()).spawn().map_err(|source| RemoteError::SpawnSsh { source })?;
    let (Some(stdin), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
        return Err(RemoteError::SpawnSsh { source: std::io::Error::other("the connection has no pipes") });
    };
    let (frames, frame_receiver) = mpsc::unbounded_channel();
    let (events, event_receiver) = mpsc::unbounded_channel();
    let parts = ReaderParts { pending: Pending::default(), events, stderr_tail: Arc::default(), sinks: Sinks::default() };
    let transport = Transport {
        name: target.name(),
        frames,
        pending: parts.pending.clone(),
        next_id: AtomicU64::new(1),
        stderr_tail: parts.stderr_tail.clone(),
        sinks: parts.sinks.clone(),
        _child: Mutex::new(child),
    };
    tokio::spawn(write_requests(stdin, frame_receiver));
    tokio::spawn(read_stderr(stderr, parts.stderr_tail.clone()));
    tokio::spawn(read_frames(stdout, parts));
    Ok((transport, event_receiver))
}

fn build_command(target: &MachineTarget) -> Command {
    match target {
        MachineTarget::Ssh { host } => build_ssh_command(host, &format!("\"{REMOTE_BINARY_PATH}\" serve --stdio")),
        MachineTarget::Local { binary } => {
            let mut command = Command::new(binary);
            command.args(["serve", "--stdio"]).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
            command
        }
    }
}

async fn write_requests(mut stdin: ChildStdin, mut frames: mpsc::UnboundedReceiver<RequestFrame>) {
    while let Some(frame) = frames.recv().await {
        if write_frame(&mut stdin, &frame).await.is_err() {
            break;
        }
    }
}

async fn read_stderr(stderr: ChildStderr, tail: Arc<Mutex<String>>) {
    let mut lines = BufReader::new(stderr).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if !line.trim().is_empty() {
            *lock(&tail) = line.trim().to_string();
        }
    }
}

async fn read_frames(stdout: ChildStdout, parts: ReaderParts) {
    let mut reader = BufReader::new(stdout);
    while let Ok(Some(frame)) = read_frame::<ServerFrame>(&mut reader).await {
        if let Some(event) = apply_frame(frame, &parts) {
            let _ = parts.events.send(event);
        }
    }
    lock(&parts.pending).clear();
    finish_all_terminals(&parts.sinks);
    tokio::time::sleep(Duration::from_millis(100)).await;
    let reason = lock(&parts.stderr_tail).clone();
    let _ = parts.events.send(MachineEvent::Disconnected { reason });
}

fn apply_frame(frame: ServerFrame, parts: &ReaderParts) -> Option<MachineEvent> {
    match frame {
        ServerFrame::Reply { id, reply } => {
            if let Some(sender) = lock(&parts.pending).remove(&id) {
                let _ = sender.send(reply);
            }
            None
        }
        ServerFrame::TerminalOutput { terminal_id, bytes } => {
            send_output(&parts.sinks, terminal_id, &bytes);
            None
        }
        ServerFrame::TerminalExited { terminal_id } => {
            finish_terminal(&parts.sinks, terminal_id);
            None
        }
        ServerFrame::AgentsChanged { agents } => Some(MachineEvent::AgentsChanged { agents }),
        ServerFrame::WorkspacesChanged { workspaces } => Some(MachineEvent::WorkspacesChanged { workspaces }),
        ServerFrame::TerminalsChanged { terminals } => Some(MachineEvent::TerminalsChanged { terminals }),
        ServerFrame::FilesChanged { workspace, paths } => Some(MachineEvent::FilesChanged { workspace, paths }),
        ServerFrame::AgentEvent { agent_id, sequence, event } => Some(MachineEvent::Agent { agent_id, sequence, event }),
    }
}

impl Transport {
    pub(super) fn send_notice(&self, request: Request) {
        let _ = self.frames.send(RequestFrame { id: 0, request });
    }

    pub(super) async fn send_request(&self, request: Request) -> Result<Reply, RemoteError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = oneshot::channel();
        lock(&self.pending).insert(id, sender);
        if self.frames.send(RequestFrame { id, request }).is_err() {
            return Err(self.build_disconnect());
        }
        match tokio::time::timeout(REPLY_TIMEOUT, receiver).await {
            Ok(Ok(Reply::Failed { message })) => Err(RemoteError::Daemon { host: self.name.clone(), message }),
            Ok(Ok(reply)) => Ok(reply),
            Ok(Err(_)) => Err(self.build_disconnect()),
            Err(_) => Err(RemoteError::Timeout { host: self.name.clone(), seconds: REPLY_TIMEOUT.as_secs() }),
        }
    }

    fn build_disconnect(&self) -> RemoteError {
        let reason = lock(&self.stderr_tail).clone();
        RemoteError::Disconnected { host: self.name.clone(), reason }
    }
}
