use std::sync::Arc;

use tokio::sync::oneshot;

use super::super::terminal_output::TerminalOutput;
use super::{Connection, FrameSender, Outgoing, lock, send_frame};
use crate::protocol::{Reply, ServerFrame, decode_bytes, encode_bytes};
use crate::terminal::TerminalSize;

const STREAM_CHUNK: usize = 64 * 1024;

impl Connection {
    pub(super) fn watch_terminal(&self, id: u64, terminal_id: u32) {
        let output = match self.registry.terminals.find_output(terminal_id) {
            Ok(output) => output,
            Err(message) => return self.send_reply(id, Reply::Failed { message }),
        };
        self.send_reply(id, Reply::Done);
        let stream = tokio::spawn(stream_terminal(terminal_id, output, self.frames.clone()));
        if let Some(previous) = lock(&self.streams).insert(terminal_id, stream) {
            previous.abort();
        }
    }

    pub(super) fn unwatch_terminal(&self, terminal_id: u32) {
        if let Some(stream) = lock(&self.streams).remove(&terminal_id) {
            stream.abort();
        }
    }

    pub(super) fn write_terminal(&self, terminal_id: u32, text: &str) {
        let written = decode_bytes(text)
            .map_err(|err| format!("the input was not base64: {err}"))
            .and_then(|bytes| self.registry.terminals.write(terminal_id, &bytes));
        if let Err(message) = written {
            log_terminal_failure("write to", terminal_id, &message);
        }
    }

    pub(super) fn resize_terminal(&self, terminal_id: u32, size: TerminalSize) {
        if let Err(message) = self.registry.terminals.resize(terminal_id, &size) {
            log_terminal_failure("resize", terminal_id, &message);
        }
    }

    pub(super) fn stop_streams(&self) {
        lock(&self.streams).drain().for_each(|(_, stream)| stream.abort());
    }
}

fn log_terminal_failure(action: &str, terminal_id: u32, message: &str) {
    tracing::warn!("Could not {action} terminal {terminal_id}: {message}");
}

async fn stream_terminal(terminal_id: u32, output: Arc<TerminalOutput>, frames: FrameSender) {
    let mut marks = output.subscribe();
    let mut offset = 0;
    loop {
        let mark = *marks.borrow_and_update();
        while offset < mark.end {
            let (from, bytes) = output.read_from(offset, STREAM_CHUNK);
            if bytes.is_empty() {
                break;
            }
            offset = from + bytes.len() as u64;
            let frame = ServerFrame::TerminalOutput { terminal_id, bytes: encode_bytes(&bytes) };
            if !send_and_wait(&frames, frame).await {
                return;
            }
        }
        if mark.is_exited {
            send_frame(&frames, ServerFrame::TerminalExited { terminal_id });
            return;
        }
        if marks.changed().await.is_err() {
            return;
        }
    }
}

async fn send_and_wait(frames: &FrameSender, frame: ServerFrame) -> bool {
    let (written, is_written) = oneshot::channel();
    if frames.send(Outgoing { frame, written: Some(written) }).is_err() {
        return false;
    }
    is_written.await.is_ok()
}
