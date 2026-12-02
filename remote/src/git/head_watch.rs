use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use super::branch::find_git_folder;

const DEBOUNCE: Duration = Duration::from_millis(200);
const HEAD_NAME: &str = "HEAD";

type EventReceiver = mpsc::Receiver<notify::Result<notify::Event>>;

pub struct HeadWatcher {
    watcher: RecommendedWatcher,
    folders: BTreeSet<PathBuf>,
}

impl HeadWatcher {
    pub fn start<F>(on_change: F) -> Result<Self, String>
    where
        F: Fn() + Send + 'static,
    {
        let (sender, receiver) = mpsc::channel();
        let watcher = notify::recommended_watcher(sender).map_err(|error| error.to_string())?;
        std::thread::spawn(move || run_change_loop(&receiver, on_change));
        Ok(Self { watcher, folders: BTreeSet::new() })
    }

    pub fn watch_workspaces(&mut self, workspaces: &[String]) {
        let wanted: BTreeSet<PathBuf> =
            workspaces.iter().filter_map(|workspace| find_git_folder(Path::new(workspace))).collect();
        for folder in self.folders.difference(&wanted) {
            let _ = self.watcher.unwatch(folder);
        }
        let added: Vec<PathBuf> = wanted.difference(&self.folders).cloned().collect();
        self.folders = wanted;
        for folder in added {
            if let Err(error) = self.watcher.watch(&folder, RecursiveMode::NonRecursive) {
                log_watch_failure(&folder, &error);
                self.folders.remove(&folder);
            }
        }
    }
}

fn is_head_event(event: &notify::Result<notify::Event>) -> bool {
    let Ok(event) = event else { return false };
    let is_head = |path: &PathBuf| path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with(HEAD_NAME));
    event.paths.iter().any(is_head)
}

fn run_change_loop<F: Fn()>(receiver: &EventReceiver, on_change: F) {
    while let Ok(first) = receiver.recv() {
        let mut is_changed = is_head_event(&first);
        while let Ok(next) = receiver.recv_timeout(DEBOUNCE) {
            is_changed |= is_head_event(&next);
        }
        if is_changed {
            on_change();
        }
    }
}

fn log_watch_failure(folder: &Path, error: &notify::Error) {
    tracing::warn!("Could not watch the git folder {}: {error}", folder.display());
}
