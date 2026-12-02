use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use gpui_kit::{AnyWindowHandle, App, AsyncApp, Context, WeakEntity};
use stynx_remote::RemoteWorkspace;
use stynx_remote::workspace::{WorkspaceRoot, WorkspaceWatcher};

use crate::application::workspace_files::WorkspaceFiles;
use crate::runtime;
use crate::state::remote::{MachineChoice, RemoteEvent};

use super::{IdeEvent, IdeState};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum FilesKey {
    Local(String),
    Remote { machine: String, workspace: String },
}

pub(super) enum FilesWatch {
    Local { _watcher: WorkspaceWatcher },
    Remote { _watch: RemoteWatch },
}

pub(super) struct RemoteWatch(RemoteWorkspace);

impl Drop for RemoteWatch {
    fn drop(&mut self) {
        self.0.unwatch_files();
    }
}

impl IdeState {
    pub(super) fn attach_current(&mut self, cx: &mut Context<Self>) {
        let key = self.find_files_key(cx);
        if key != self.files_key {
            self.show_workspace(key, cx);
        } else if self.is_link_stale(cx) {
            self.connect_files(cx);
        }
    }

    fn find_files_key(&self, cx: &App) -> Option<FilesKey> {
        let remote = self.remote.read(cx);
        match remote.selected() {
            MachineChoice::Local => self.app.read(cx).workspace_path().map(|path| FilesKey::Local(path.to_string())),
            MachineChoice::Remote(machine) => {
                let workspace = remote.find_selected_workspace(machine)?.to_string();
                Some(FilesKey::Remote { machine: machine.clone(), workspace })
            }
        }
    }

    fn build_files(&self, key: &FilesKey, cx: &App) -> Result<Option<WorkspaceFiles>, String> {
        match key {
            FilesKey::Local(path) => WorkspaceRoot::new(path).map(|root| Some(WorkspaceFiles::Local(root))),
            FilesKey::Remote { machine, workspace } => {
                let link = self.remote.read(cx).find_machine_link(machine);
                Ok(link.map(|link| WorkspaceFiles::Remote(RemoteWorkspace::new(link, workspace.clone()))))
            }
        }
    }

    fn show_workspace(&mut self, key: Option<FilesKey>, cx: &mut Context<Self>) {
        self.park_workspace(cx);
        self.files_key = key;
        let restored = self.restore_workspace();
        self.connect_files(cx);
        cx.emit(IdeEvent::RootChanged);
        for path in restored {
            cx.emit(IdeEvent::DocumentOpened { path });
        }
        cx.notify();
    }

    fn is_link_stale(&self, cx: &App) -> bool {
        let Some(FilesKey::Remote { machine, .. }) = &self.files_key else { return false };
        let Some(link) = self.remote.read(cx).find_machine_link(machine) else { return false };
        match &self.files {
            Some(WorkspaceFiles::Remote(remote)) => !Arc::ptr_eq(remote.link(), &link),
            _ => true,
        }
    }

    fn connect_files(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.files_key.clone() else { return };
        match self.build_files(&key, cx) {
            Ok(Some(files)) => {
                self._watch = self.start_watch(&files, cx);
                self.files = Some(files);
                self.refresh_workspace(cx);
            }
            Ok(None) => self.set_message(build_unready_message(&key), cx),
            Err(error) => self.set_message(error, cx),
        }
    }

    fn refresh_workspace(&mut self, cx: &mut Context<Self>) {
        let folders: Vec<String> = self.expanded.iter().cloned().collect();
        for folder in folders {
            self.load_dir(folder, cx);
        }
        self.file_index = Arc::new(Vec::new());
        self.refresh_git(cx);
        let paths: Vec<String> = self.tabs.iter().filter(|tab| tab.document().is_some()).map(|tab| tab.path.clone()).collect();
        for path in paths {
            self.refresh_from_disk(&path, cx);
        }
        cx.notify();
    }

    fn start_watch(&mut self, files: &WorkspaceFiles, cx: &mut Context<Self>) -> Option<FilesWatch> {
        match files {
            WorkspaceFiles::Local(root) => self.start_local_watch(root, cx).map(|watcher| FilesWatch::Local { _watcher: watcher }),
            WorkspaceFiles::Remote(remote) => Some(FilesWatch::Remote { _watch: start_remote_watch(remote, cx) }),
        }
    }

    fn start_local_watch(&mut self, root: &WorkspaceRoot, cx: &mut Context<Self>) -> Option<WorkspaceWatcher> {
        let (sender, mut receiver) = futures::channel::mpsc::unbounded::<Vec<String>>();
        let watcher = WorkspaceWatcher::start(root.clone(), move |paths| {
            let _ = sender.unbounded_send(paths);
        });
        self._fs_task = Some(cx.spawn(async move |this, cx| {
            while let Some(paths) = receiver.next().await {
                if this.update(cx, |ide, cx| ide.on_files_changed(paths, cx)).is_err() {
                    break;
                }
            }
        }));
        watcher.map_err(|error| self.message = format!("File watching is off: {error}").into()).ok()
    }

    pub(super) fn apply_remote_event(&mut self, event: &RemoteEvent, cx: &mut Context<Self>) {
        let RemoteEvent::FilesChanged { machine, workspace, paths } = event;
        let key = FilesKey::Remote { machine: machine.clone(), workspace: workspace.clone() };
        if self.files_key.as_ref() == Some(&key) {
            self.on_files_changed(paths.clone(), cx);
        }
    }

    fn on_files_changed(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
        self.refresh_dirs(&paths, cx);
        for path in &paths {
            self.refresh_from_disk(path, cx);
        }
        self.refresh_git(cx);
    }

    pub(super) fn on_agent_edited(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(relative) = self.resolve_relative(path) else { return };
        self.on_files_changed(vec![relative], cx);
    }

    pub fn resolve_relative(&self, path: &str) -> Option<String> {
        self.files.as_ref()?.resolve_relative(path)
    }

    pub(super) fn open_external_path(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(relative) = self.resolve_relative(path) else { return };
        let window = self.window;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(30)).await;
            open_in_window(this, window, relative, None, cx);
        })
        .detach();
    }
}

fn start_remote_watch(remote: &RemoteWorkspace, cx: &mut Context<IdeState>) -> RemoteWatch {
    let watched = remote.clone();
    cx.spawn(async move |this, cx| {
        let started = runtime::run(async move { watched.watch_files().await.map_err(|err| err.to_string()) }).await;
        if let Err(error) = started {
            this.update(cx, |ide, cx| ide.set_message(format!("File watching is off: {error}"), cx)).ok();
        }
    })
    .detach();
    RemoteWatch(remote.clone())
}

fn build_unready_message(key: &FilesKey) -> String {
    match key {
        FilesKey::Local(path) => format!("Could not open {path}."),
        FilesKey::Remote { machine, .. } => format!("Connect to {machine} to see the files of this workspace."),
    }
}

pub(super) fn open_in_window(
    this: WeakEntity<IdeState>,
    window: AnyWindowHandle,
    path: String,
    reveal: Option<(u32, u32)>,
    cx: &mut AsyncApp,
) {
    let _ = window.update(cx, |_, window, cx| {
        this.update(cx, |ide, cx| ide.open_file_at(path, reveal, window, cx))
    });
}
