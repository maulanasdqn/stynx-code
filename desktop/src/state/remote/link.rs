use std::time::Duration;

use std::sync::Arc;

use gpui_kit::{Context, Task};
use stynx_remote::{MachineTarget, RemoteError};

use super::{Connected, LinkState, MachineChoice, RemoteState};

const RETRY_DELAYS: [Duration; 4] =
    [Duration::from_secs(5), Duration::from_secs(15), Duration::from_secs(30), Duration::from_secs(60)];

pub(super) struct Retry {
    attempt: usize,
    _timer: Task<()>,
}

pub(super) struct LinkFailure {
    pub message: String,
    pub can_retry: bool,
}

impl LinkFailure {
    fn from_error(error: &RemoteError) -> Self {
        let can_retry = !matches!(error, RemoteError::OutdatedStynx { .. });
        Self { message: error.to_string(), can_retry }
    }

    pub fn from_message(message: String) -> Self {
        Self { message, can_retry: true }
    }

    pub fn into_link_state(self) -> LinkState {
        if self.can_retry { LinkState::Failed(self.message) } else { LinkState::Outdated(self.message) }
    }
}

pub(super) async fn open_link(target: MachineTarget) -> Result<Connected, LinkFailure> {
    let failure = |error: RemoteError| LinkFailure::from_error(&error);
    let (link, events) = stynx_remote::connect_machine(&target).await.map_err(failure)?;
    let agents = link.list_agents().await.map_err(failure)?;
    let workspaces = link.list_workspaces().await.map_err(failure)?;
    let terminals = link.list_terminals().await.map_err(failure)?;
    Ok(Connected { link: Arc::new(link), events, agents, workspaces, terminals })
}

impl RemoteState {
    pub(super) fn schedule_retry(&mut self, machine: &str, cx: &mut Context<Self>) {
        let last = RETRY_DELAYS.len() - 1;
        let attempt = self.retries.get(machine).map_or(0, |retry| (retry.attempt + 1).min(last));
        let delay = RETRY_DELAYS[attempt];
        let name = machine.to_string();
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update(cx, |remote, cx| remote.connect(name, cx)).ok();
        });
        self.retries.insert(machine.to_string(), Retry { attempt, _timer: timer });
        tracing::info!("Scheduled a new link to {machine} in {} seconds.", delay.as_secs());
    }

    pub(super) fn restore_selection(&mut self, machine: &str, cx: &mut Context<Self>) {
        if self.selected != MachineChoice::Remote(machine.to_string()) {
            return;
        }
        let open_id = self.open.as_ref().filter(|open| open.machine == machine).map(|open| open.agent_id.clone());
        let agent = open_id.and_then(|id| self.list_agents(machine).iter().find(|agent| agent.id == id).cloned());
        match agent {
            Some(agent) => self.open_agent(machine.to_string(), agent, cx),
            None => self.open_selected_workspace(machine, cx),
        }
    }
}
