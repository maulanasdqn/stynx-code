use std::path::PathBuf;

pub(super) fn resolve_workspace(workspace: &str) -> Result<PathBuf, String> {
    let home = stynx_core::config::resolve_home_dir().unwrap_or_default();
    let path = match workspace.trim() {
        "~" => home,
        text => text.strip_prefix("~/").map_or_else(|| PathBuf::from(text), |rest| home.join(rest)),
    };
    match std::fs::canonicalize(&path) {
        Ok(path) if path.is_dir() => Ok(path),
        _ => Err(format!("The folder {workspace} does not exist on this machine. Use an absolute path or a path that starts with ~/.")),
    }
}

pub(super) async fn read_branch(workspace: &str) -> Option<String> {
    let output = tokio::process::Command::new("git")
        .args(["-C", workspace, "rev-parse", "--abbrev-ref", "HEAD"])
        .stderr(std::process::Stdio::null())
        .output()
        .await
        .ok()?;
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !branch.is_empty()).then_some(branch)
}
