use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Command, Stdio};

use super::resolve_stynx_path;
use crate::error::RemoteError;

const LOG_NAME: &str = "serve.log";

pub(super) fn start_daemon_process() -> Result<(), RemoteError> {
    let binary = std::env::current_exe().map_err(|source| RemoteError::from_io(Path::new("stynx"), source))?;
    let log_path = resolve_stynx_path(LOG_NAME)?;
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| RemoteError::from_io(parent, source))?;
    }
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|source| RemoteError::from_io(&log_path, source))?;
    build_daemon_command(&binary)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .process_group(0)
        .spawn()
        .map_err(|source| RemoteError::from_io(&binary, source))?;
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn build_daemon_command(binary: &Path) -> Command {
    let mut command = Command::new(binary);
    command.arg("serve");
    command
}

#[cfg(target_os = "linux")]
const SYSTEMD_RUN: &str = "systemd-run";

#[cfg(target_os = "linux")]
const USER_SCOPE_ARGS: [&str; 4] = ["--user", "--scope", "--quiet", "--collect"];

#[cfg(target_os = "linux")]
fn build_daemon_command(binary: &Path) -> Command {
    if is_session_scoped() && can_start_user_scope() {
        let mut command = Command::new(SYSTEMD_RUN);
        command.args(USER_SCOPE_ARGS).arg(binary).arg("serve");
        return command;
    }
    let mut command = Command::new(binary);
    command.arg("serve");
    command
}

#[cfg(target_os = "linux")]
fn is_session_scoped() -> bool {
    std::fs::read_to_string("/proc/self/cgroup").is_ok_and(|groups| groups.contains("/session-"))
}

#[cfg(target_os = "linux")]
fn can_start_user_scope() -> bool {
    Command::new(SYSTEMD_RUN)
        .args(USER_SCOPE_ARGS)
        .arg("true")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}
