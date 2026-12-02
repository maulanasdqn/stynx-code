mod git;

use std::future::Future;
use std::path::Path;

use stynx_remote::workspace::{
    FileContent, FileNode, FileUpdate, SaveResult, SearchQuery, SearchResult, WorkspaceRoot, files, index, search,
};
use stynx_remote::{RemoteError, RemoteWorkspace};

use crate::runtime;

#[derive(Clone)]
pub enum WorkspaceFiles {
    Local(WorkspaceRoot),
    Remote(RemoteWorkspace),
}

async fn run_remote<F, T>(request: F) -> Result<T, String>
where
    F: Future<Output = Result<T, RemoteError>> + Send + 'static,
    T: Send + 'static,
{
    runtime::run(async move { request.await.map_err(|err| err.to_string()) }).await
}

impl WorkspaceFiles {
    pub fn local_path(&self) -> Option<&Path> {
        match self {
            Self::Local(root) => Some(root.path()),
            Self::Remote(_) => None,
        }
    }

    pub fn name(&self) -> String {
        let path = match self {
            Self::Local(root) => root.path().to_string_lossy().to_string(),
            Self::Remote(remote) => remote.path().to_string(),
        };
        path.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_string()
    }

    pub fn resolve_relative(&self, path: &str) -> Option<String> {
        if !path.starts_with('/') {
            return Some(path.to_string());
        }
        match self {
            Self::Local(root) => root
                .resolve_relative(Path::new(path))
                .or_else(|| root.resolve_relative(&std::fs::canonicalize(path).ok()?)),
            Self::Remote(remote) => path.strip_prefix(remote.path())?.strip_prefix('/').map(str::to_string),
        }
        .filter(|relative| !relative.starts_with(".."))
    }

    pub async fn list_folder(self, folder: String) -> Result<Vec<FileNode>, String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || files::list_dir(&root, &folder)).await,
            Self::Remote(remote) => run_remote(async move { remote.list_folder(folder).await }).await,
        }
    }

    pub async fn load_file(self, path: String) -> Result<FileContent, String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || files::read(&root, &path)).await,
            Self::Remote(remote) => run_remote(async move { remote.load_file(path).await }).await,
        }
    }

    pub async fn save_file(self, update: FileUpdate) -> Result<SaveResult, String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || files::save(&root, &update)).await,
            Self::Remote(remote) => run_remote(async move { remote.save_file(update).await }).await,
        }
    }

    pub async fn create_entry(self, path: String, is_folder: bool) -> Result<(), String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || files::create(&root, &path, is_folder)).await,
            Self::Remote(remote) if is_folder => run_remote(async move { remote.create_folder(path).await }).await,
            Self::Remote(remote) => run_remote(async move { remote.create_file(path).await }).await,
        }
    }

    pub async fn rename_entry(self, from: String, to: String) -> Result<(), String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || files::rename(&root, &from, &to)).await,
            Self::Remote(remote) => run_remote(async move { remote.rename_entry(from, to).await }).await,
        }
    }

    pub async fn delete_entry(self, path: String) -> Result<(), String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || files::delete(&root, &path)).await,
            Self::Remote(remote) => run_remote(async move { remote.delete_entry(path).await }).await,
        }
    }

    pub async fn list_files(self) -> Result<Vec<String>, String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || Ok(index::list_files(&root))).await,
            Self::Remote(remote) => run_remote(async move { remote.list_files().await }).await,
        }
    }

    pub async fn search_files(self, query: SearchQuery) -> Result<SearchResult, String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || search::search(&root, &query)).await,
            Self::Remote(remote) => run_remote(async move { remote.search_files(query).await }).await,
        }
    }
}
