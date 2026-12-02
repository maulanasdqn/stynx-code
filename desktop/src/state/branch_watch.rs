use std::collections::HashMap;
use std::path::Path;

use futures::StreamExt as _;
use gpui_kit::{Context, Entity, Subscription, Task};
use stynx_remote::git::{HeadWatcher, load_branch};

use crate::state::app_state::AppState;

pub struct LocalBranches {
    app: Entity<AppState>,
    branches: HashMap<String, String>,
    watched: Vec<String>,
    watcher: Option<HeadWatcher>,
    _changes: Task<()>,
    _subscription: Subscription,
}

impl LocalBranches {
    pub fn new(app: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&app, |branches, _, cx| branches.watch_recent(cx));
        let (sender, mut receiver) = futures::channel::mpsc::unbounded::<()>();
        let watcher = HeadWatcher::start(move || {
            let _ = sender.unbounded_send(());
        });
        let changes = cx.spawn(async move |this, cx| {
            while receiver.next().await.is_some() && this.update(cx, |branches, cx| branches.refresh(cx)).is_ok() {}
        });
        let watcher = watcher.map_err(|error| log_watch_failure(&error)).ok();
        let mut branches = Self {
            app,
            branches: HashMap::new(),
            watched: Vec::new(),
            watcher,
            _changes: changes,
            _subscription: subscription,
        };
        branches.watch_recent(cx);
        branches
    }

    pub fn find_branch(&self, workspace: &str) -> Option<&str> {
        self.branches.get(workspace).map(String::as_str)
    }

    fn watch_recent(&mut self, cx: &mut Context<Self>) {
        let recent = self.app.read(cx).recent_workspaces();
        if recent == self.watched.as_slice() {
            return;
        }
        self.watched = recent.to_vec();
        if let Some(watcher) = self.watcher.as_mut() {
            watcher.watch_workspaces(&self.watched);
        }
        self.refresh(cx);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let load = |path: &String| load_branch(Path::new(path)).map(|branch| (path.clone(), branch));
        let branches: HashMap<String, String> = self.watched.iter().filter_map(load).collect();
        if branches != self.branches {
            self.branches = branches;
            cx.notify();
        }
    }
}

fn log_watch_failure(error: &str) {
    tracing::warn!("Could not watch the branches of the local workspaces: {error}");
}
