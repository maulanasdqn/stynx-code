use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::broadcast;

use super::AgentRegistry;
use crate::git::{HeadWatcher, load_branch};
use crate::protocol::{ServerFrame, WorkspaceSummary};
use crate::serve::folders::resolve_workspace;

pub(super) struct WorkspaceStatus {
    frames: broadcast::Sender<ServerFrame>,
    sent: Mutex<Vec<WorkspaceSummary>>,
    heads: Mutex<Option<HeadWatcher>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn build_summaries(paths: &[String]) -> Vec<WorkspaceSummary> {
    let build = |path: &String| WorkspaceSummary { path: path.clone(), branch: load_branch(Path::new(path)) };
    paths.iter().map(build).collect()
}

impl WorkspaceStatus {
    pub fn new(frames: broadcast::Sender<ServerFrame>) -> Self {
        Self { frames, sent: Mutex::default(), heads: Mutex::default() }
    }

    fn refresh(&self, paths: &[String]) -> Vec<WorkspaceSummary> {
        if let Some(heads) = lock(&self.heads).as_mut() {
            heads.watch_workspaces(paths);
        }
        let summaries = build_summaries(paths);
        let mut sent = lock(&self.sent);
        if *sent != summaries {
            sent.clone_from(&summaries);
            let _ = self.frames.send(ServerFrame::WorkspacesChanged { workspaces: summaries.clone() });
        }
        summaries
    }
}

impl AgentRegistry {
    pub fn list_workspaces(&self) -> Vec<WorkspaceSummary> {
        build_summaries(&self.workspaces.list())
    }

    pub fn add_workspace(&self, path: &str) -> Result<Vec<WorkspaceSummary>, String> {
        let path = resolve_workspace(path)?;
        self.workspaces.add(&path);
        Ok(self.announce_workspaces())
    }

    pub fn remove_workspace(&self, path: &str) -> Vec<WorkspaceSummary> {
        self.workspaces.remove(path);
        self.announce_workspaces()
    }

    fn announce_workspaces(&self) -> Vec<WorkspaceSummary> {
        let summaries = self.status.refresh(&self.workspaces.list());
        self.refresh_agent_branches();
        summaries
    }

    pub fn start_branch_watch(self: &Arc<Self>) {
        let registry = Arc::downgrade(self);
        let started = HeadWatcher::start(move || {
            if let Some(registry) = registry.upgrade() {
                registry.announce_workspaces();
            }
        });
        match started {
            Ok(watcher) => *lock(&self.status.heads) = Some(watcher),
            Err(error) => tracing::warn!("Could not watch the branches of the workspaces: {error}"),
        }
        self.announce_workspaces();
    }

    pub(super) fn refresh_agent_branches(&self) {
        let workspaces: Vec<(String, String)> =
            self.lock().iter().map(|(id, agent)| (id.clone(), agent.summary.workspace.clone())).collect();
        let branches: Vec<_> =
            workspaces.into_iter().map(|(id, workspace)| (id, load_branch(Path::new(&workspace)))).collect();
        let mut is_changed = false;
        for (id, branch) in branches {
            if let Some(agent) = self.lock().get_mut(&id)
                && agent.summary.branch != branch
            {
                agent.summary.branch = branch;
                is_changed = true;
            }
        }
        if is_changed {
            self.announce();
        }
    }
}
