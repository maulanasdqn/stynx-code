use serde::{Deserialize, Serialize};

use crate::git::GitAction;
use crate::workspace::{FileUpdate, SearchQuery};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum WorkspaceRequest {
    ListFolder { folder: String },
    LoadFile { path: String },
    SaveFile { update: FileUpdate },
    CreateEntry { path: String, is_folder: bool },
    RenameEntry { from: String, to: String },
    DeleteEntry { path: String },
    ListFiles,
    SearchFiles { query: SearchQuery },
    LoadGitStatus,
    LoadGitDiff { path: String, is_staged: bool },
    ApplyGitAction { action: GitAction },
}
