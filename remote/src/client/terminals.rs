use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::MachineLink;
use super::transport::lock;
use crate::error::RemoteError;
use crate::protocol::{Reply, Request, TerminalSummary, decode_bytes, encode_bytes};
use crate::terminal::TerminalSize;

pub struct TerminalSink {
    pub on_output: Box<dyn Fn(Vec<u8>) + Send>,
    pub on_exit: Box<dyn FnOnce() + Send>,
}

pub(super) type Sinks = Arc<Mutex<HashMap<u32, TerminalSink>>>;

pub(super) fn send_output(sinks: &Sinks, terminal_id: u32, text: &str) {
    let Ok(bytes) = decode_bytes(text) else {
        tracing::warn!("Dropped output of terminal {terminal_id} because it was not base64.");
        return;
    };
    if let Some(sink) = lock(sinks).get(&terminal_id) {
        (sink.on_output)(bytes);
    }
}

pub(super) fn finish_terminal(sinks: &Sinks, terminal_id: u32) {
    let sink = lock(sinks).remove(&terminal_id);
    if let Some(sink) = sink {
        (sink.on_exit)();
    }
}

pub(super) fn finish_all_terminals(sinks: &Sinks) {
    let drained: Vec<TerminalSink> = lock(sinks).drain().map(|(_, sink)| sink).collect();
    drained.into_iter().for_each(|sink| (sink.on_exit)());
}

impl MachineLink {
    pub async fn list_terminals(&self) -> Result<Vec<TerminalSummary>, RemoteError> {
        match self.transport.send_request(Request::ListTerminals).await? {
            Reply::Terminals { terminals } => Ok(terminals),
            _ => Err(self.build_unexpected()),
        }
    }

    pub async fn open_terminal(&self, workspace: String, size: TerminalSize) -> Result<TerminalSummary, RemoteError> {
        let request = Request::OpenTerminal { workspace, columns: size.columns, lines: size.lines };
        match self.transport.send_request(request).await? {
            Reply::TerminalOpened { terminal } => Ok(terminal),
            _ => Err(self.build_unexpected()),
        }
    }

    pub async fn watch_terminal(&self, terminal_id: u32, sink: TerminalSink) -> Result<(), RemoteError> {
        lock(&self.transport.sinks).insert(terminal_id, sink);
        let result = self.send_request(Request::WatchTerminal { terminal_id }).await;
        if result.is_err() {
            finish_terminal(&self.transport.sinks, terminal_id);
        }
        result
    }

    pub fn unwatch_terminal(&self, terminal_id: u32) {
        lock(&self.transport.sinks).remove(&terminal_id);
        self.transport.send_notice(Request::UnwatchTerminal { terminal_id });
    }

    pub fn write_terminal(&self, terminal_id: u32, bytes: &[u8]) {
        self.transport.send_notice(Request::WriteTerminal { terminal_id, bytes: encode_bytes(bytes) });
    }

    pub fn resize_terminal(&self, terminal_id: u32, size: &TerminalSize) {
        let request = Request::ResizeTerminal { terminal_id, columns: size.columns, lines: size.lines };
        self.transport.send_notice(request);
    }

    pub async fn close_terminal(&self, terminal_id: u32) -> Result<(), RemoteError> {
        self.send_request(Request::CloseTerminal { terminal_id }).await
    }
}
