mod replies;
mod terminal_stream;
mod workspace_replies;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::io::{AsyncBufReadExt as _, BufReader};
use tokio::net::UnixStream;
use tokio::net::unix::OwnedWriteHalf;
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio::task::JoinHandle;

use super::registry::AgentRegistry;
use crate::protocol::{Reply, Request, RequestFrame, ServerFrame, write_frame};
use replies::build_reply;
use workspace_replies::{FileWatches, WorkspaceCall};

type Watches = Arc<Mutex<HashMap<String, u64>>>;
type FrameSender = mpsc::UnboundedSender<Outgoing>;

struct Outgoing {
    frame: ServerFrame,
    written: Option<oneshot::Sender<()>>,
}

struct Connection {
    registry: Arc<AgentRegistry>,
    watches: Watches,
    streams: Mutex<HashMap<u32, JoinHandle<()>>>,
    file_watches: FileWatches,
    frames: FrameSender,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn send_frame(frames: &FrameSender, frame: ServerFrame) -> bool {
    frames.send(Outgoing { frame, written: None }).is_ok()
}

pub(super) async fn run_connection(stream: UnixStream, registry: Arc<AgentRegistry>) {
    let (read_half, write_half) = stream.into_split();
    let (frames, frame_receiver) = mpsc::unbounded_channel();
    let writer = tokio::spawn(write_frames(write_half, frame_receiver));
    let connection = Connection {
        registry,
        watches: Watches::default(),
        streams: Mutex::default(),
        file_watches: FileWatches::default(),
        frames,
    };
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
    connection.stop_streams();
    drop(connection);
    let _ = writer.await;
}

impl Connection {
    fn answer_frame(&self, frame: RequestFrame) {
        let RequestFrame { id, request } = frame;
        match request {
            Request::WatchAgent { agent_id } => self.start_watch(id, &agent_id),
            Request::WatchTerminal { terminal_id } => self.watch_terminal(id, terminal_id),
            Request::UnwatchTerminal { terminal_id } => self.unwatch_terminal(terminal_id),
            Request::WriteTerminal { terminal_id, bytes } => self.write_terminal(terminal_id, &bytes),
            Request::ResizeTerminal { terminal_id, columns, lines } => {
                self.resize_terminal(terminal_id, crate::terminal::TerminalSize { columns, lines });
            }
            Request::Workspace { workspace, request } => self.answer_workspace_request(id, WorkspaceCall { workspace, request }),
            Request::WatchFiles { workspace } => self.watch_files(id, workspace),
            Request::UnwatchFiles { workspace } => self.unwatch_files(&workspace),
            request => self.send_reply(id, build_reply(&self.registry, request)),
        }
    }

    fn send_reply(&self, id: u64, reply: Reply) {
        send_frame(&self.frames, ServerFrame::Reply { id, reply });
    }

    fn reject_line(&self, line: &str, err: &serde_json::Error) {
        let value: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
        let Some(id) = value.get("id").and_then(serde_json::Value::as_u64) else { return };
        let message = format!("The daemon could not read the request: {err}. Update stynx on this machine.");
        self.send_reply(id, Reply::Failed { message });
    }

    fn start_watch(&self, id: u64, agent_id: &str) {
        let mut watched = lock(&self.watches);
        let reply = match self.registry.watch(agent_id) {
            Ok((events, sequence)) => {
                watched.insert(agent_id.to_string(), sequence);
                Reply::History { events, sequence }
            }
            Err(message) => Reply::Failed { message },
        };
        self.send_reply(id, reply);
    }
}

async fn write_frames(mut writer: OwnedWriteHalf, mut frames: mpsc::UnboundedReceiver<Outgoing>) {
    while let Some(outgoing) = frames.recv().await {
        if write_frame(&mut writer, &outgoing.frame).await.is_err() {
            break;
        }
        if let Some(written) = outgoing.written {
            let _ = written.send(());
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
        if is_wanted(&frame, &watches) && !send_frame(&frames, frame) {
            return;
        }
    }
}

fn is_wanted(frame: &ServerFrame, watches: &Watches) -> bool {
    let ServerFrame::AgentEvent { agent_id, sequence, .. } = frame else { return true };
    lock(watches).get(agent_id).is_some_and(|mark| sequence > mark)
}
