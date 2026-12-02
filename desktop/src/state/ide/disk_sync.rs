use gpui_kit::{Context, Window};

use stynx_remote::workspace::{FileContent, FileUpdate, files};
use crate::runtime;

use super::{IdeEvent, IdeState, TabContent, extract_name};

impl IdeState {
    pub fn save_active(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.active_tab().filter(|tab| tab.document().is_some()).map(|tab| tab.path.clone()) {
            self.save(path, cx);
        }
    }

    pub fn save(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        let Some(document) = self.find_document(&path) else { return };
        let content = document.editor.read(cx).value().to_string();
        let expected = document.fingerprint.clone();
        cx.spawn(async move |this, cx| {
            let saved = {
                let path = path.clone();
                runtime::run_blocking(move || files::save(&root, &FileUpdate { path, content, expected })).await
            };
            this.update(cx, |ide, cx| match saved {
                Ok(result) if result.conflict => {
                    if let Some(tab) = ide.tabs.iter_mut().find(|tab| tab.key == path) {
                        tab.conflict = true;
                        if let TabContent::Text(document) = &mut tab.content {
                            document.disk_fingerprint = Some(result.fingerprint);
                        }
                    }
                    cx.notify();
                }
                Ok(result) => {
                    ide.set_tab_saved(&path, result.fingerprint);
                    ide.set_message(format!("Saved {}", extract_name(&path)), cx);
                    cx.emit(IdeEvent::DocumentSaved { path: path.clone() });
                    ide.refresh_git(cx);
                }
                Err(error) => ide.set_message(error, cx),
            })
            .ok();
        })
        .detach();
    }

    fn set_tab_saved(&mut self, path: &str, fingerprint: String) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) {
            tab.dirty = false;
            tab.conflict = false;
            if let TabContent::Text(document) = &mut tab.content {
                document.fingerprint = fingerprint;
                document.disk_fingerprint = None;
            }
        }
    }

    pub fn refresh_from_disk(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(document) = self.find_document(path) else { return };
        let Some(root) = self.root.clone() else { return };
        let known = document.fingerprint.clone();
        let path = path.to_string();
        let window = self.window;
        cx.spawn(async move |this, cx| {
            let read = {
                let path = path.clone();
                runtime::run_blocking(move || files::read(&root, &path)).await
            };
            let _ = window.update(cx, |_, window, cx| {
                this.update(cx, |ide, cx| ide.apply_disk_read(&path, read, &known, window, cx))
            });
        })
        .detach();
    }

    fn apply_disk_read(
        &mut self,
        path: &str,
        read: Result<FileContent, String>,
        known: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) else { return };
        let dirty = tab.dirty;
        let TabContent::Text(document) = &mut tab.content else { return };
        let file = match read {
            Ok(file) => file,
            Err(_) => {
                tab.conflict = true;
                cx.notify();
                return;
            }
        };
        if file.fingerprint == known {
            return;
        }
        let Some(content) = file.content else { return };
        if dirty {
            document.disk_fingerprint = Some(file.fingerprint);
            tab.conflict = true;
            cx.notify();
            return;
        }
        let editor = document.editor.clone();
        document.fingerprint = file.fingerprint;
        editor.update(cx, |editor, cx| editor.replace_all(content, window, cx));
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) {
            tab.dirty = false;
            tab.conflict = false;
        }
        cx.notify();
    }

    pub fn resolve_conflict(&mut self, path: String, keep_mine: bool, cx: &mut Context<Self>) {
        if keep_mine {
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) {
                tab.conflict = false;
                if let TabContent::Text(document) = &mut tab.content
                    && let Some(disk) = document.disk_fingerprint.take()
                {
                    document.fingerprint = disk;
                }
            }
            self.save(path, cx);
            return;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) {
            tab.dirty = false;
            if let TabContent::Text(document) = &mut tab.content {
                document.fingerprint = String::new();
            }
        }
        self.refresh_from_disk(&path, cx);
    }
}
