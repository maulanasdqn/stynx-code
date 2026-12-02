use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::super::folders::resolve_workspace;
use super::{Connection, FrameSender, lock, send_frame};
use crate::git::{diff, ops, status};
use crate::protocol::{Reply, ServerFrame, WorkspaceRequest};
use crate::workspace::{WorkspaceRoot, WorkspaceWatcher, files, index, search};

pub(super) type FileWatches = Arc<Mutex<HashMap<String, WorkspaceWatcher>>>;

pub(super) struct WorkspaceCall {
    pub workspace: String,
    pub request: WorkspaceRequest,
}

impl Connection {
    pub(super) fn answer_workspace_request(&self, id: u64, call: WorkspaceCall) {
        let frames = self.frames.clone();
        tokio::task::spawn_blocking(move || {
            let reply = build_workspace_reply(&call.workspace, call.request).unwrap_or_else(|message| Reply::Failed { message });
            send_frame(&frames, ServerFrame::Reply { id, reply });
        });
    }

    pub(super) fn watch_files(&self, id: u64, workspace: String) {
        let (frames, watches) = (self.frames.clone(), self.file_watches.clone());
        tokio::task::spawn_blocking(move || {
            let reply = match start_file_watch(&frames, &workspace) {
                Ok(watcher) => {
                    tracing::info!("Started a file watch in {workspace}.");
                    lock(&watches).insert(workspace, watcher);
                    Reply::Done
                }
                Err(message) => Reply::Failed { message: format!("Could not watch the files in {workspace}: {message}") },
            };
            send_frame(&frames, ServerFrame::Reply { id, reply });
        });
    }

    pub(super) fn unwatch_files(&self, workspace: &str) {
        lock(&self.file_watches).remove(workspace);
    }
}

fn open_root(workspace: &str) -> Result<WorkspaceRoot, String> {
    let path = resolve_workspace(workspace)?;
    WorkspaceRoot::new(&path.to_string_lossy())
}

fn start_file_watch(frames: &FrameSender, workspace: &str) -> Result<WorkspaceWatcher, String> {
    let root = open_root(workspace)?;
    let (frames, workspace) = (frames.clone(), workspace.to_string());
    WorkspaceWatcher::start(root, move |paths| {
        send_frame(&frames, ServerFrame::FilesChanged { workspace: workspace.clone(), paths });
    })
}

fn build_workspace_reply(workspace: &str, request: WorkspaceRequest) -> Result<Reply, String> {
    let root = open_root(workspace)?;
    match request {
        WorkspaceRequest::ListFolder { folder } => files::list_dir(&root, &folder).map(|entries| Reply::Entries { entries }),
        WorkspaceRequest::LoadFile { path } => files::read(&root, &path).map(|file| Reply::File { file }),
        WorkspaceRequest::SaveFile { update } => files::save(&root, &update).map(|result| Reply::Saved { result }),
        WorkspaceRequest::CreateEntry { path, is_folder } => files::create(&root, &path, is_folder).map(|()| Reply::Done),
        WorkspaceRequest::RenameEntry { from, to } => files::rename(&root, &from, &to).map(|()| Reply::Done),
        WorkspaceRequest::DeleteEntry { path } => files::delete(&root, &path).map(|()| Reply::Done),
        WorkspaceRequest::ListFiles => Ok(Reply::Files { files: index::list_files(&root) }),
        WorkspaceRequest::SearchFiles { query } => search::search(&root, &query).map(|result| Reply::Found { result }),
        request => build_git_reply(&root, request),
    }
}

fn build_git_reply(root: &WorkspaceRoot, request: WorkspaceRequest) -> Result<Reply, String> {
    let workspace = root.path();
    match request {
        WorkspaceRequest::LoadGitStatus => status::load_status(workspace).map(|status| Reply::GitStatus { status }),
        WorkspaceRequest::LoadGitDiff { path, is_staged } => {
            diff::load_diff(workspace, &path, is_staged).map(|diff| Reply::GitDiff { diff })
        }
        WorkspaceRequest::ApplyGitAction { action } => ops::apply_action(workspace, &action).map(|()| Reply::Done),
        _ => Ok(Reply::Done),
    }
}
