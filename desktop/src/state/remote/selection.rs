use gpui_kit::{Context, Task};
use stynx_remote::{AgentSummary, WorkspaceSummary};

use super::RemoteState;
use crate::runtime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MachineChoice {
    Local,
    Remote(String),
}

impl MachineChoice {
    pub fn remote_name(&self) -> Option<&str> {
        match self {
            Self::Local => None,
            Self::Remote(machine) => Some(machine),
        }
    }
}

impl RemoteState {
    pub fn selected(&self) -> &MachineChoice {
        &self.selected
    }

    pub fn find_selected_workspace(&self, machine: &str) -> Option<&str> {
        self.selected_workspaces.get(machine).map(String::as_str)
    }

    pub fn list_workspace_agents(&self, machine: &str, workspace: &str) -> Vec<AgentSummary> {
        let agents = self.list_agents(machine).iter().filter(|agent| agent.workspace == workspace);
        let mut agents: Vec<_> = agents.cloned().collect();
        agents.sort_by_key(|agent| std::cmp::Reverse(read_agent_number(&agent.id)));
        agents
    }

    pub fn select_machine(&mut self, choice: MachineChoice, cx: &mut Context<Self>) {
        if self.selected == choice {
            return;
        }
        self.selected = choice.clone();
        match choice {
            MachineChoice::Local => self.close_agent_view(cx),
            MachineChoice::Remote(machine) => {
                self.close_agent_view(cx);
                self.open_selected_workspace(&machine, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn open_selected_workspace(&mut self, machine: &str, cx: &mut Context<Self>) {
        let workspaces = self.list_workspaces(machine);
        let remembered =
            self.find_selected_workspace(machine).filter(|path| workspaces.iter().any(|known| known.path == *path));
        let Some(workspace) = remembered.or_else(|| workspaces.first().map(|first| first.path.as_str())) else { return };
        let workspace = workspace.to_string();
        self.select_workspace(machine, workspace, cx);
    }

    pub(super) fn open_first_workspace(&mut self, machine: &str, cx: &mut Context<Self>) {
        let is_selected = self.selected == MachineChoice::Remote(machine.to_string());
        if is_selected && self.find_selected_workspace(machine).is_none() {
            self.open_selected_workspace(machine, cx);
        }
    }

    pub fn select_workspace(&mut self, machine: &str, workspace: String, cx: &mut Context<Self>) {
        self.selected_workspaces.insert(machine.to_string(), workspace.clone());
        match self.list_workspace_agents(machine, &workspace).into_iter().next() {
            Some(agent) => self.open_agent(machine.to_string(), agent, cx),
            None => self.open_draft(machine, workspace, cx),
        }
        cx.notify();
    }

    pub fn start_new_agent(&mut self, machine: &str, cx: &mut Context<Self>) {
        let Some(workspace) = self.find_selected_workspace(machine).map(str::to_string) else { return };
        self.open_draft(machine, workspace, cx);
    }

    pub fn add_workspace(&mut self, machine: &str, path: String, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        let Some(link) = self.find_link(machine) else {
            return Task::ready(Err(format!("{machine} is not connected. Check the machine, then try again.")));
        };
        let machine = machine.to_string();
        cx.spawn(async move |this, cx| {
            let added = runtime::run(async move {
                let before = link.list_workspaces().await.map_err(|err| err.to_string())?;
                let after = link.add_workspace(path).await.map_err(|err| err.to_string())?;
                let is_new = |summary: &WorkspaceSummary| !before.iter().any(|known| known.path == summary.path);
                Ok(after.into_iter().find(is_new).map(|summary| summary.path))
            })
            .await?;
            if let Some(workspace) = added {
                this.update(cx, |remote, cx| remote.select_workspace(&machine, workspace, cx)).ok();
            }
            Ok(())
        })
    }

    pub fn remove_workspace(&mut self, machine: &str, path: String, cx: &mut Context<Self>) {
        let Some(link) = self.find_link(machine) else { return };
        if self.find_selected_workspace(machine) == Some(path.as_str()) {
            self.selected_workspaces.remove(machine);
        }
        cx.spawn(async move |_, _| {
            let _ = runtime::run(async move { link.remove_workspace(path).await.map_err(|err| err.to_string()) }).await;
        })
        .detach();
    }
}

fn read_agent_number(id: &str) -> u64 {
    id.rsplit('-').next().and_then(|number| number.parse().ok()).unwrap_or_default()
}
