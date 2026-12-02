use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::{Mutex, OnceLock};

static GIT_LOCK: Mutex<()> = Mutex::new(());
static PATH_FINDER: OnceLock<fn() -> Option<&'static str>> = OnceLock::new();

pub fn set_path_finder(finder: fn() -> Option<&'static str>) {
    let _ = PATH_FINDER.set(finder);
}

fn apply_search_path(command: &mut std::process::Command) {
    if let Some(path) = PATH_FINDER.get().and_then(|finder| finder()) {
        command.env("PATH", path);
    }
}

pub fn run_git(dir: &Path, args: &[&str]) -> Result<Output, String> {
    let _guard = GIT_LOCK.lock().map_err(|err| err.to_string())?;
    let mut command = std::process::Command::new("git");
    apply_search_path(&mut command);
    command
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| format!("failed to run git: {error}"))
}

pub fn format_failure(output: &Output, fallback: &str) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    [stderr, stdout].into_iter().find(|text| !text.is_empty()).unwrap_or_else(|| fallback.to_string())
}

pub fn run(dir: &Path, args: &[&str], fallback: &str) -> Result<Output, String> {
    let output = run_git(dir, args)?;
    if output.status.success() { Ok(output) } else { Err(format_failure(&output, fallback)) }
}

pub fn find_repo_root(workspace: &Path) -> Option<PathBuf> {
    let output = run_git(workspace, &["rev-parse", "--show-toplevel"]).ok()?;
    if !output.status.success() {
        return None;
    }
    let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
    std::fs::canonicalize(root).ok()
}

pub fn has_head(root: &Path) -> bool {
    run_git(root, &["rev-parse", "--verify", "-q", "HEAD"]).is_ok_and(|output| output.status.success())
}
