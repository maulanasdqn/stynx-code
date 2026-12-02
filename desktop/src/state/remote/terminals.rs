use std::sync::Arc;

use gpui_kit::{Context, Task};
use stynx_remote::terminal::TerminalSize;
use stynx_remote::{MachineLink, TerminalSummary};

use super::{MachineChoice, RemoteState};
use crate::runtime;

const DEFAULT_COLUMNS: u16 = 80;
const DEFAULT_LINES: u16 = 24;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TerminalTarget {
    pub machine: String,
    pub workspace: String,
}

impl RemoteState {
    pub fn find_terminal_target(&self) -> Option<TerminalTarget> {
        let MachineChoice::Remote(machine) = self.selected() else { return None };
        self.find_link(machine)?;
        let workspace = self.find_selected_workspace(machine)?.to_string();
        Some(TerminalTarget { machine: machine.clone(), workspace })
    }

    pub fn find_machine_link(&self, machine: &str) -> Option<Arc<MachineLink>> {
        self.find_link(machine)
    }

    pub fn has_terminal(&self, machine: &str, terminal_id: u32) -> bool {
        self.machines.get(machine).is_some_and(|entry| entry.terminals.iter().any(|terminal| terminal.id == terminal_id))
    }

    pub fn list_terminals(&self, target: &TerminalTarget) -> Vec<TerminalSummary> {
        let Some(entry) = self.machines.get(&target.machine) else { return Vec::new() };
        entry.terminals.iter().filter(|terminal| terminal.workspace == target.workspace).cloned().collect()
    }

    pub fn open_terminal(&mut self, target: &TerminalTarget, cx: &mut Context<Self>) -> Task<Result<TerminalSummary, String>> {
        let Some(link) = self.find_link(&target.machine) else {
            return Task::ready(Err(format!("{} is not connected. Check the machine, then try again.", target.machine)));
        };
        let (machine, workspace) = (target.machine.clone(), target.workspace.clone());
        cx.spawn(async move |this, cx| {
            let size = TerminalSize { columns: DEFAULT_COLUMNS, lines: DEFAULT_LINES };
            let terminal = runtime::run(async move {
                link.open_terminal(workspace, size).await.map_err(|err| err.to_string())
            })
            .await?;
            this.update(cx, |remote, cx| remote.add_terminal(&machine, terminal.clone(), cx)).ok();
            Ok(terminal)
        })
    }

    fn add_terminal(&mut self, machine: &str, terminal: TerminalSummary, cx: &mut Context<Self>) {
        let Some(entry) = self.machines.get_mut(machine) else { return };
        if !entry.terminals.iter().any(|known| known.id == terminal.id) {
            entry.terminals.push(terminal);
            cx.notify();
        }
    }

    pub fn close_terminal(&mut self, machine: &str, terminal_id: u32, cx: &mut Context<Self>) {
        let Some(link) = self.find_link(machine) else { return };
        if let Some(entry) = self.machines.get_mut(machine) {
            entry.terminals.retain(|terminal| terminal.id != terminal_id);
            cx.notify();
        }
        cx.spawn(async move |_, _| {
            let closed = runtime::run(async move { link.close_terminal(terminal_id).await.map_err(|err| err.to_string()) });
            if let Err(message) = closed.await {
                tracing::warn!("Could not close terminal {terminal_id}: {message}");
            }
        })
        .detach();
    }
}
