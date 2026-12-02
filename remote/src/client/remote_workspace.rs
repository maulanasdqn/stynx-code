use std::sync::Arc;

use super::MachineLink;
use crate::error::RemoteError;
use crate::git::{GitAction, GitDiff, GitStatus};
use crate::protocol::{Reply, Request, WorkspaceRequest};
use crate::workspace::{FileContent, FileNode, FileUpdate, SaveResult, SearchQuery, SearchResult};

#[derive(Clone)]
pub struct RemoteWorkspace {
    link: Arc<MachineLink>,
    path: String,
}

impl RemoteWorkspace {
    pub fn new(link: Arc<MachineLink>, path: String) -> Self {
        Self { link, path }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn link(&self) -> &Arc<MachineLink> {
        &self.link
    }

    async fn send(&self, request: WorkspaceRequest) -> Result<Reply, RemoteError> {
        let request = Request::Workspace { workspace: self.path.clone(), request };
        self.link.transport.send_request(request).await
    }

    async fn send_action(&self, request: WorkspaceRequest) -> Result<(), RemoteError> {
        match self.send(request).await? {
            Reply::Done => Ok(()),
            _ => Err(self.link.build_unexpected()),
        }
    }

    pub async fn list_folder(&self, folder: String) -> Result<Vec<FileNode>, RemoteError> {
        match self.send(WorkspaceRequest::ListFolder { folder }).await? {
            Reply::Entries { entries } => Ok(entries),
            _ => Err(self.link.build_unexpected()),
        }
    }

    pub async fn load_file(&self, path: String) -> Result<FileContent, RemoteError> {
        match self.send(WorkspaceRequest::LoadFile { path }).await? {
            Reply::File { file } => Ok(file),
            _ => Err(self.link.build_unexpected()),
        }
    }

    pub async fn save_file(&self, update: FileUpdate) -> Result<SaveResult, RemoteError> {
        match self.send(WorkspaceRequest::SaveFile { update }).await? {
            Reply::Saved { result } => Ok(result),
            _ => Err(self.link.build_unexpected()),
        }
    }

    pub async fn create_file(&self, path: String) -> Result<(), RemoteError> {
        self.send_action(WorkspaceRequest::CreateEntry { path, is_folder: false }).await
    }

    pub async fn create_folder(&self, path: String) -> Result<(), RemoteError> {
        self.send_action(WorkspaceRequest::CreateEntry { path, is_folder: true }).await
    }

    pub async fn rename_entry(&self, from: String, to: String) -> Result<(), RemoteError> {
        self.send_action(WorkspaceRequest::RenameEntry { from, to }).await
    }

    pub async fn delete_entry(&self, path: String) -> Result<(), RemoteError> {
        self.send_action(WorkspaceRequest::DeleteEntry { path }).await
    }

    pub async fn list_files(&self) -> Result<Vec<String>, RemoteError> {
        match self.send(WorkspaceRequest::ListFiles).await? {
            Reply::Files { files } => Ok(files),
            _ => Err(self.link.build_unexpected()),
        }
    }

    pub async fn search_files(&self, query: SearchQuery) -> Result<SearchResult, RemoteError> {
        match self.send(WorkspaceRequest::SearchFiles { query }).await? {
            Reply::Found { result } => Ok(result),
            _ => Err(self.link.build_unexpected()),
        }
    }

    pub async fn load_git_status(&self) -> Result<GitStatus, RemoteError> {
        match self.send(WorkspaceRequest::LoadGitStatus).await? {
            Reply::GitStatus { status } => Ok(status),
            _ => Err(self.link.build_unexpected()),
        }
    }

    pub async fn load_git_diff(&self, path: String, is_staged: bool) -> Result<GitDiff, RemoteError> {
        match self.send(WorkspaceRequest::LoadGitDiff { path, is_staged }).await? {
            Reply::GitDiff { diff } => Ok(diff),
            _ => Err(self.link.build_unexpected()),
        }
    }

    pub async fn apply_git_action(&self, action: GitAction) -> Result<(), RemoteError> {
        self.send_action(WorkspaceRequest::ApplyGitAction { action }).await
    }

    pub async fn watch_files(&self) -> Result<(), RemoteError> {
        self.link.send_request(Request::WatchFiles { workspace: self.path.clone() }).await
    }

    pub fn unwatch_files(&self) {
        self.link.transport.send_notice(Request::UnwatchFiles { workspace: self.path.clone() });
    }
}
