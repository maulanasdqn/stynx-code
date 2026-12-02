use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::broadcast;

use super::folders::resolve_workspace;
use super::terminal_output::TerminalOutput;
use crate::protocol::{ServerFrame, TerminalSummary};
use crate::terminal::{ShellCallbacks, ShellRequest, TerminalRegistry, TerminalSize, detect_shell};

struct HostedTerminal {
    summary: TerminalSummary,
    output: Arc<TerminalOutput>,
}

pub(super) struct TerminalHost {
    shells: Mutex<TerminalRegistry>,
    terminals: Mutex<BTreeMap<u32, HostedTerminal>>,
    frames: broadcast::Sender<ServerFrame>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn find_shell_name() -> String {
    let shell = detect_shell();
    shell.rsplit('/').next().unwrap_or(&shell).to_string()
}

impl TerminalHost {
    pub fn new(frames: broadcast::Sender<ServerFrame>) -> Self {
        Self { shells: Mutex::default(), terminals: Mutex::default(), frames }
    }

    pub fn list_terminals(&self) -> Vec<TerminalSummary> {
        lock(&self.terminals).values().map(|terminal| terminal.summary.clone()).collect()
    }

    fn announce(&self) {
        let _ = self.frames.send(ServerFrame::TerminalsChanged { terminals: self.list_terminals() });
    }

    pub fn open_terminal(self: &Arc<Self>, workspace: &str, size: TerminalSize) -> Result<TerminalSummary, String> {
        let path = resolve_workspace(workspace)?;
        let output = Arc::new(TerminalOutput::default());
        let (sink, exit_output, host) = (output.clone(), output.clone(), Arc::downgrade(self));
        let request = ShellRequest { shell: None, cwd: &path, size };
        let callbacks = ShellCallbacks {
            on_output: move |bytes: Vec<u8>| sink.append(&bytes),
            on_exit: move || {
                exit_output.mark_exited();
                if let Some(host) = host.upgrade() {
                    host.remove_exited();
                }
            },
        };
        let id = lock(&self.shells).open(request, callbacks)?;
        let summary = TerminalSummary { id, workspace: path.display().to_string(), shell: find_shell_name() };
        lock(&self.terminals).insert(id, HostedTerminal { summary: summary.clone(), output: output.clone() });
        tracing::info!("Opened terminal {id} in {}.", summary.workspace);
        if output.is_exited() {
            self.remove_exited();
        }
        self.announce();
        Ok(summary)
    }

    fn remove_exited(&self) {
        let exited: Vec<u32> = {
            let mut terminals = lock(&self.terminals);
            let ids: Vec<u32> =
                terminals.iter().filter(|(_, terminal)| terminal.output.is_exited()).map(|(id, _)| *id).collect();
            ids.iter().for_each(|id| drop(terminals.remove(id)));
            ids
        };
        if exited.is_empty() {
            return;
        }
        let mut shells = lock(&self.shells);
        exited.iter().for_each(|id| shells.close(*id));
        drop(shells);
        self.announce();
    }

    pub fn find_output(&self, terminal_id: u32) -> Result<Arc<TerminalOutput>, String> {
        lock(&self.terminals)
            .get(&terminal_id)
            .map(|terminal| terminal.output.clone())
            .ok_or_else(|| format!("No terminal has the id {terminal_id}. Open a new terminal."))
    }

    pub fn write(&self, terminal_id: u32, bytes: &[u8]) -> Result<(), String> {
        lock(&self.shells).write(terminal_id, bytes)
    }

    pub fn resize(&self, terminal_id: u32, size: &TerminalSize) -> Result<(), String> {
        lock(&self.shells).resize(terminal_id, size)
    }

    pub fn close_terminal(&self, terminal_id: u32) -> Result<(), String> {
        let terminal = lock(&self.terminals).remove(&terminal_id);
        let Some(terminal) = terminal else {
            return Err(format!("No terminal has the id {terminal_id}. Refresh the terminal list."));
        };
        lock(&self.shells).close(terminal_id);
        terminal.output.mark_exited();
        tracing::info!("Closed terminal {terminal_id}.");
        self.announce();
        Ok(())
    }

    pub fn close_all(&self) {
        lock(&self.terminals).values().for_each(|terminal| terminal.output.mark_exited());
        lock(&self.terminals).clear();
        lock(&self.shells).close_all();
    }
}
