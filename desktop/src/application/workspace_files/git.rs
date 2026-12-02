use stynx_remote::git::{GitAction, GitDiff, GitStatus, diff, ops, status};

use super::{WorkspaceFiles, run_remote};
use crate::runtime;

impl WorkspaceFiles {
    pub async fn load_git_status(self) -> Result<GitStatus, String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || status::load_status(root.path())).await,
            Self::Remote(remote) => run_remote(async move { remote.load_git_status().await }).await,
        }
    }

    pub async fn load_git_diff(self, path: String, is_staged: bool) -> Result<GitDiff, String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || diff::load_diff(root.path(), &path, is_staged)).await,
            Self::Remote(remote) => run_remote(async move { remote.load_git_diff(path, is_staged).await }).await,
        }
    }

    pub async fn apply_git_action(self, action: GitAction) -> Result<(), String> {
        match self {
            Self::Local(root) => runtime::run_blocking(move || ops::apply_action(root.path(), &action)).await,
            Self::Remote(remote) => run_remote(async move { remote.apply_git_action(action).await }).await,
        }
    }
}
