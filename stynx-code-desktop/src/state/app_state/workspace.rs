use std::sync::Arc;

use gpui_kit::{Context, PathPromptOptions};

use crate::application::session::{self, Session, session_info};
use crate::runtime;

use super::{AppEvent, AppState};

const MAX_INDEX_ENTRIES: usize = 3000;
const IGNORED_DIRS: [&str; 8] =
    ["node_modules", "target", ".git", "build", "DerivedData", "dist", ".next", "gen"];

impl AppState {
    pub fn boot(&mut self, launch: Option<String>, cx: &mut Context<Self>) {
        match launch.or_else(|| self.prefs.recent_workspaces.first().cloned()) {
            Some(path) => self.open_workspace_then(Some(path), None, true, cx),
            None => self.choose_workspace(cx),
        }
    }

    pub fn choose_workspace(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| {
            let path = picked
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
                .and_then(|paths| paths.into_iter().next());
            this.update(cx, |app, cx| match path {
                Some(path) => {
                    app.open_workspace(Some(path.to_string_lossy().to_string()), None, cx)
                }
                None if app.session.is_none() => {
                    app.needs_workspace = true;
                    app.set_status("No workspace", cx);
                }
                None => {}
            })
            .ok();
        })
        .detach();
    }

    pub fn open_workspace(
        &mut self,
        path: Option<String>,
        provider: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.open_workspace_then(path, provider, false, cx);
    }

    fn open_workspace_then(
        &mut self,
        path: Option<String>,
        provider: Option<String>,
        choose_on_failure: bool,
        cx: &mut Context<Self>,
    ) {
        if self.starting {
            return;
        }
        self.starting = true;
        self.boot_error = None;
        self.set_status("Starting…", cx);
        let sink = self.sink();
        cx.spawn(async move |this, cx| {
            let started = runtime::run(session::start(path, provider, sink)).await;
            this.update(cx, |app, cx| {
                app.starting = false;
                match started {
                    Ok(session) => app.adopt(session, cx),
                    Err(error) => {
                        app.boot_error = Some(error);
                        app.set_status("Init failed", cx);
                        if choose_on_failure {
                            app.choose_workspace(cx);
                        }
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn adopt(&mut self, session: Arc<Session>, cx: &mut Context<Self>) {
        let info = session_info(&session);
        let workspace_changed = self
            .info
            .as_ref()
            .is_some_and(|previous| previous.workspace_path != info.workspace_path);
        if let Some(previous) = self.session.replace(session.clone()) {
            previous.cancel();
        }
        session.set_mode(self.mode.permission_mode());
        session.set_thinking(self.thinking);
        self.interns = info.interns.clone();
        self.prefs.remember_workspace(&info.workspace_path);
        self.rebuild_file_index(info.workspace_path.clone(), cx);
        self.info = Some(info);
        self.needs_workspace = false;
        self.boot_error = None;
        self.set_status("Ready", cx);
        self.refresh_sessions(cx);
        cx.emit(AppEvent::SessionStarted { workspace_changed });
    }

    pub fn switch_provider(&mut self, provider: String, cx: &mut Context<Self>) {
        let path = self.workspace_path().map(str::to_string);
        self.open_workspace(path, Some(provider), cx);
    }

    pub fn forget_workspace(&mut self, path: &str, cx: &mut Context<Self>) {
        self.prefs.forget_workspace(path);
        cx.notify();
    }

    fn rebuild_file_index(&mut self, root: String, cx: &mut Context<Self>) {
        self._index_task = Some(cx.spawn(async move |this, cx| {
            let index = runtime::blocking(move || Ok(list_project_files(&root))).await;
            this.update(cx, |app, cx| {
                app.file_index = Arc::new(index.unwrap_or_default());
                cx.notify();
            })
            .ok();
        }));
    }
}

fn list_project_files(root: &str) -> Vec<String> {
    let base = std::path::PathBuf::from(root);
    let mut out = Vec::new();
    walk(&base, &base, &mut out);
    out.sort();
    out
}

fn walk(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if out.len() >= MAX_INDEX_ENTRIES {
            return;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || IGNORED_DIRS.contains(&name.as_str()) {
            continue;
        }
        if path.is_dir() {
            walk(base, &path, out);
        } else if let Ok(relative) = path.strip_prefix(base) {
            out.push(relative.to_string_lossy().to_string());
        }
    }
}
