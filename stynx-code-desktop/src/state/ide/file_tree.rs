use std::collections::HashSet;
use std::sync::Arc;

use gpui_kit::{Context, Window};

use crate::application::workspace::{fs_ops, index};
use crate::domain::ide_fs::FileNode;
use crate::runtime;

use super::workspace_root::open_in_window;
use super::{IdeState, extract_parent};

impl IdeState {
    pub fn find_children(&self, dir: &str) -> Option<&[FileNode]> {
        self.tree.get(dir).map(Vec::as_slice)
    }

    pub fn is_expanded(&self, dir: &str) -> bool {
        self.expanded.contains(dir)
    }

    pub fn load_dir(&mut self, dir: String, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        cx.spawn(async move |this, cx| {
            let listing = {
                let dir = dir.clone();
                runtime::run_blocking(move || fs_ops::list_dir(&root, &dir)).await
            };
            this.update(cx, |ide, cx| match listing {
                Ok(nodes) => {
                    ide.tree.insert(dir, nodes);
                    cx.notify();
                }
                Err(error) => ide.set_message(error, cx),
            })
            .ok();
        })
        .detach();
    }

    pub fn toggle_dir(&mut self, dir: &str, cx: &mut Context<Self>) {
        if !self.expanded.remove(dir) {
            self.expanded.insert(dir.to_string());
            if !self.tree.contains_key(dir) {
                self.load_dir(dir.to_string(), cx);
            }
        }
        cx.notify();
    }

    pub fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.expanded = HashSet::from([String::new()]);
        cx.notify();
    }

    pub fn refresh_dirs(&mut self, paths: &[String], cx: &mut Context<Self>) {
        let dirs: HashSet<String> = paths.iter().map(|path| extract_parent(path).to_string()).collect();
        for dir in dirs {
            if self.tree.contains_key(&dir) {
                self.load_dir(dir, cx);
            }
        }
        self.file_index = Arc::new(Vec::new());
    }

    pub fn ensure_index(&mut self, cx: &mut Context<Self>) {
        if !self.file_index.is_empty() {
            return;
        }
        let Some(root) = self.root.clone() else { return };
        cx.spawn(async move |this, cx| {
            let files = runtime::run_blocking(move || Ok(index::list_files(&root))).await.unwrap_or_default();
            this.update(cx, |ide, cx| {
                ide.file_index = Arc::new(files);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn create_entry(&mut self, path: String, is_dir: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        let dir = extract_parent(&path).to_string();
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let created = {
                let path = path.clone();
                runtime::run_blocking(move || fs_ops::create(&root, &path, is_dir)).await
            };
            let ok = this
                .update(cx, |ide, cx| match created {
                    Ok(()) => {
                        ide.refresh_dirs(std::slice::from_ref(&path), cx);
                        if !dir.is_empty() && !ide.expanded.contains(&dir) {
                            ide.toggle_dir(&dir, cx);
                        }
                        true
                    }
                    Err(error) => {
                        ide.set_message(error, cx);
                        false
                    }
                })
                .unwrap_or(false);
            if ok && !is_dir {
                open_in_window(this, window_handle, path, None, cx);
            }
        })
        .detach();
    }

    pub fn rename_entry(&mut self, from: String, to: String, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        cx.spawn(async move |this, cx| {
            let renamed = {
                let (from, to) = (from.clone(), to.clone());
                runtime::run_blocking(move || fs_ops::rename(&root, &from, &to)).await
            };
            this.update(cx, |ide, cx| match renamed {
                Ok(()) => {
                    ide.refresh_dirs(&[from.clone(), to.clone()], cx);
                    ide.rename_tab(&from, &to, cx);
                }
                Err(error) => ide.set_message(error, cx),
            })
            .ok();
        })
        .detach();
    }

    pub fn delete_entry(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        cx.spawn(async move |this, cx| {
            let deleted = {
                let path = path.clone();
                runtime::run_blocking(move || fs_ops::delete(&root, &path)).await
            };
            this.update(cx, |ide, cx| match deleted {
                Ok(()) => {
                    ide.refresh_dirs(std::slice::from_ref(&path), cx);
                    let prefix = format!("{path}/");
                    let closing: Vec<String> = ide
                        .tabs
                        .iter()
                        .filter(|tab| tab.path == path || tab.path.starts_with(&prefix))
                        .map(|tab| tab.key.clone())
                        .collect();
                    for key in closing {
                        ide.remove_tab(&key, cx);
                    }
                }
                Err(error) => ide.set_message(error, cx),
            })
            .ok();
        })
        .detach();
    }
}
