use std::time::Duration;

use gpui_kit::component::diff::{DiffFile, DiffState};
use gpui_kit::{AppContext as _, Context};

use crate::application::git;
use crate::domain::ide_git::GitStatus;
use crate::runtime;

use super::{IdeState, Tab, TabContent, detect_language, extract_name};

impl IdeState {
    pub fn git(&self) -> &GitStatus {
        &self.git
    }

    pub fn git_busy(&self) -> bool {
        self.git_busy
    }

    pub fn git_change_count(&self) -> usize {
        self.git.staged.len() + self.git.unstaged.len() + self.git.conflicted.len()
    }

    pub fn refresh_git(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_path() else { return };
        self._git_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let status = runtime::run_blocking(move || git::status::load_status(&root)).await;
            this.update(cx, |ide, cx| {
                match status {
                    Ok(status) => ide.git = status,
                    Err(error) => ide.message = error.into(),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    pub fn run_git_action(
        &mut self,
        action: impl FnOnce(&std::path::Path) -> Result<(), String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_path() else { return };
        self.git_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run_blocking(move || action(&root)).await;
            this.update(cx, |ide, cx| {
                ide.git_busy = false;
                if let Err(error) = result {
                    ide.message = error.into();
                }
                ide.refresh_git(cx);
                for path in ide.tabs.iter().filter(|tab| tab.document().is_some()).map(|tab| tab.path.clone()).collect::<Vec<_>>() {
                    ide.refresh_from_disk(&path, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn open_diff(&mut self, path: String, staged: bool, cx: &mut Context<Self>) {
        let Some(root) = self.root_path() else { return };
        let key = format!("diff:{staged}:{path}");
        if self.tabs.iter().any(|tab| tab.key == key) {
            self.tabs.retain(|tab| tab.key != key);
        }
        cx.spawn(async move |this, cx| {
            let diff = {
                let path = path.clone();
                runtime::run_blocking(move || git::diff::load_diff(&root, &path, staged)).await
            };
            this.update(cx, |ide, cx| {
                let diff = match diff {
                    Ok(diff) => diff,
                    Err(error) => return ide.set_message(error, cx),
                };
                let content = if diff.too_large {
                    TabContent::Large
                } else if diff.binary {
                    TabContent::Binary
                } else {
                    let patch = compute_unified_patch(&path, &diff.original, &diff.modified);
                    let files = DiffFile::parse(&patch)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|file| file.with_language(detect_language(&path)))
                        .collect::<Vec<_>>();
                    let state = cx.new(|cx| {
                        DiffState::new(files, cx).with_mode(gpui_kit::component::diff::DiffMode::Split)
                    });
                    TabContent::Diff(state)
                };
                ide.tabs.push(Tab {
                    key: key.clone(),
                    name: format!("{} ({})", extract_name(&path), if staged { "Index" } else { "Working Tree" }),
                    path,
                    content,
                    dirty: false,
                    conflict: false,
                });
                ide.active = Some(key);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

fn compute_unified_patch(path: &str, original: &str, modified: &str) -> String {
    let body = similar::TextDiff::from_lines(original, modified)
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{path}"), &format!("b/{path}"))
        .to_string();
    format!("diff --git a/{path} b/{path}\n{body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_patch_has_git_header() {
        let patch = compute_unified_patch("a.txt", "one\ntwo\n", "one\nthree\n");
        assert!(patch.starts_with("diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n"));
        assert!(patch.contains("-two\n+three\n"));
    }
}
