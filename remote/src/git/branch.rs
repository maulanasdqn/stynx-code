use std::path::{Path, PathBuf};

const GIT_FOLDER: &str = ".git";
const HEAD_FILE: &str = "HEAD";
const GIT_FOLDER_PREFIX: &str = "gitdir: ";
const BRANCH_PREFIX: &str = "ref: refs/heads/";
const SHORT_COMMIT_LENGTH: usize = 7;

pub fn load_branch(workspace: &Path) -> Option<String> {
    let head = std::fs::read_to_string(find_git_folder(workspace)?.join(HEAD_FILE)).ok()?;
    parse_head(head.trim())
}

pub fn find_git_folder(workspace: &Path) -> Option<PathBuf> {
    workspace.ancestors().find_map(|folder| resolve_git_entry(&folder.join(GIT_FOLDER)))
}

fn resolve_git_entry(entry: &Path) -> Option<PathBuf> {
    if entry.is_dir() {
        return Some(entry.to_path_buf());
    }
    let text = std::fs::read_to_string(entry).ok()?;
    let target = text.trim().strip_prefix(GIT_FOLDER_PREFIX)?;
    Some(entry.parent()?.join(target))
}

fn parse_head(head: &str) -> Option<String> {
    if let Some(branch) = head.strip_prefix(BRANCH_PREFIX) {
        return Some(branch.to_string());
    }
    let is_commit = head.len() >= SHORT_COMMIT_LENGTH && head.chars().all(|character| character.is_ascii_hexdigit());
    is_commit.then(|| head[..SHORT_COMMIT_LENGTH].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_head_gives_branch_or_short_commit() {
        assert_eq!(parse_head("ref: refs/heads/feat/remote").as_deref(), Some("feat/remote"));
        assert_eq!(parse_head("3fb991f2c0a1e4d5b6c7d8e9f0a1b2c3d4e5f6a7").as_deref(), Some("3fb991f"));
        assert_eq!(parse_head("garbage"), None);
    }

    #[test]
    fn test_branch_follows_folders_and_worktree_files() {
        let root = std::env::temp_dir().join(format!("stynx-branch-{}", std::process::id()));
        let nested = root.join("repo/src/deep");
        std::fs::create_dir_all(root.join("repo/.git")).expect("the git folder exists");
        std::fs::create_dir_all(&nested).expect("the nested folder exists");
        std::fs::write(root.join("repo/.git/HEAD"), "ref: refs/heads/main\n").expect("HEAD is written");
        assert_eq!(load_branch(&nested).as_deref(), Some("main"));
        let worktree = root.join("worktree");
        let worktree_git = root.join("repo/.git/worktrees/side");
        std::fs::create_dir_all(&worktree).expect("the worktree exists");
        std::fs::create_dir_all(&worktree_git).expect("the worktree git folder exists");
        std::fs::write(worktree_git.join("HEAD"), "ref: refs/heads/side\n").expect("HEAD is written");
        std::fs::write(worktree.join(".git"), format!("gitdir: {}\n", worktree_git.display())).expect("the link is written");
        assert_eq!(load_branch(&worktree).as_deref(), Some("side"));
        assert_eq!(find_git_folder(&worktree), Some(worktree_git));
        let _ = std::fs::remove_dir_all(&root);
    }
}
