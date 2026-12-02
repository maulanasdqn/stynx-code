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
