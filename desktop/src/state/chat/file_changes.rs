use gpui_kit::Context;

use crate::runtime;
use crate::state::diff::{self, DiffLine, LineKind};

use super::{ChatEvent, ChatState};

const MAX_FILE_BYTES: usize = 512 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Write,
    Edit,
}

#[derive(Clone)]
pub struct FileChange {
    pub id: u64,
    pub path: String,
    pub name: String,
    pub kind: ChangeKind,
    pub diff: Option<Vec<DiffLine>>,
    pub lines: Option<Vec<String>>,
    pub adds: usize,
    pub removes: usize,
}

impl ChatState {
    pub fn changes(&self) -> &[FileChange] {
        &self.changes
    }

    pub(super) fn add_file_change(&mut self, tool: &str, input: &str, cx: &mut Context<Self>) {
        let Ok(args) = serde_json::from_str::<serde_json::Value>(input) else { return };
        let Some(path) = args["file_path"].as_str().or_else(|| args["path"].as_str()) else {
            return;
        };
        let path = path.to_string();
        let is_local = self.remote.is_none();
        if is_local {
            cx.emit(ChatEvent::AgentEdited(path.clone()));
        }

        if tool == "file_edit"
            && let (Some(old), Some(new)) = (args["old_string"].as_str(), args["new_string"].as_str())
        {
            let old: Vec<&str> = old.split('\n').collect();
            let new: Vec<&str> = new.split('\n').collect();
            let lines = diff::compute(&old, &new);
            let adds = lines.iter().filter(|line| line.kind == LineKind::Added).count();
            let removes = lines.iter().filter(|line| line.kind == LineKind::Removed).count();
            self.push_change(path, ChangeKind::Edit, Some(lines), None, adds, removes, cx);
            return;
        }

        if tool == "file_write" && is_local {
            self.record_local_write(path, cx);
        } else if tool == "file_write" {
            self.push_change(path, ChangeKind::Write, None, None, 0, 0, cx);
        }
    }

    fn record_local_write(&mut self, path: String, cx: &mut Context<Self>) {
        let read_path = path.clone();
        cx.spawn(async move |this, cx| {
            let content = runtime::run_blocking(move || read_capped(&read_path)).await;
            this.update(cx, |chat, cx| {
                let lines: Vec<String> = match content {
                    Ok(text) => text.split('\n').map(str::to_string).collect(),
                    Err(_) => Vec::new(),
                };
                let adds = lines.len();
                chat.push_change(path, ChangeKind::Write, None, Some(lines), adds, 0, cx);
            })
            .ok();
        })
        .detach();
    }

    #[allow(clippy::too_many_arguments)]
    fn push_change(
        &mut self,
        path: String,
        kind: ChangeKind,
        diff: Option<Vec<DiffLine>>,
        lines: Option<Vec<String>>,
        adds: usize,
        removes: usize,
        cx: &mut Context<Self>,
    ) {
        let id = self.next_id();
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        self.changes.push(FileChange { id, path, name, kind, diff, lines, adds, removes });
        self.app.update(cx, |app, cx| app.set_show_files(true, cx));
        cx.emit(ChatEvent::ChangeRecorded);
        cx.notify();
    }
}

pub(super) fn read_capped(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let capped = &bytes[..bytes.len().min(MAX_FILE_BYTES)];
    Ok(String::from_utf8_lossy(capped).to_string())
}
