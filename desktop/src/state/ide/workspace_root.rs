use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use gpui_kit::{AnyWindowHandle, AsyncApp, Context, SharedString, WeakEntity};

use crate::application::workspace::{root::WorkspaceRoot, watch::WorkspaceWatcher};

use super::{IdeEvent, IdeState};

impl IdeState {
    pub(super) fn attach_current(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.app.read(cx).workspace_path().map(str::to_string) else { return };
        if self.root.as_ref().is_some_and(|root| root.path().to_string_lossy() == path) {
            return;
        }
        let root = match WorkspaceRoot::new(&path) {
            Ok(root) => root,
            Err(error) => {
                self.set_message(error, cx);
                return;
            }
        };
        let paths = self.tabs.iter().filter(|tab| tab.document().is_some()).map(|tab| tab.path.clone()).collect::<Vec<_>>();
        for path in paths {
            cx.emit(IdeEvent::DocumentClosed { path });
        }
        self.tabs.clear();
        self.active = None;
        self.tree.clear();
        self.expanded = HashSet::from([String::new()]);
        self.file_index = Arc::new(Vec::new());
        self.diagnostics.clear();
        self.message = SharedString::default();
        self.start_watcher(&root, cx);
        self.root = Some(root);
        cx.emit(IdeEvent::RootChanged);
        self.load_dir(String::new(), cx);
        self.refresh_git(cx);
        cx.notify();
    }

    fn start_watcher(&mut self, root: &WorkspaceRoot, cx: &mut Context<Self>) {
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<Vec<String>>();
        self._watcher = match WorkspaceWatcher::start(root.clone(), move |paths| {
            let _ = tx.unbounded_send(paths);
        }) {
            Ok(watcher) => Some(watcher),
            Err(error) => {
                self.message = format!("File watching is off: {error}").into();
                None
            }
        };
        self._fs_task = Some(cx.spawn(async move |this, cx| {
            while let Some(paths) = rx.next().await {
                if this.update(cx, |ide, cx| ide.on_files_changed(paths, cx)).is_err() {
                    break;
                }
            }
        }));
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
        let root = self.root.as_ref()?;
        if !path.starts_with('/') {
            return Some(path.to_string());
        }
        root.resolve_relative(std::path::Path::new(path))
            .or_else(|| {
                let canonical = std::fs::canonicalize(path).ok()?;
                root.resolve_relative(&canonical)
            })
            .filter(|relative| !relative.starts_with(".."))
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
