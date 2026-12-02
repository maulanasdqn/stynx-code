use std::process::{Output, Stdio};
use std::time::Duration;

use tokio::io::AsyncWriteExt as _;
use tokio::process::Command;

use crate::error::RemoteError;

const CONNECT_TIMEOUT_SECONDS: u64 = 8;
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(25);
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(600);

pub struct Upload<'a> {
    pub host: &'a str,
    pub script: &'a str,
    pub bytes: &'a [u8],
}

pub fn quote_shell(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

pub async fn run_remote_script(host: &str, script: &str) -> Result<String, RemoteError> {
    let mut command = build_ssh_command(host, script);
    command.stdin(Stdio::null());
    let child = command.spawn().map_err(|source| RemoteError::SpawnSsh { source })?;
    let output = wait_for_output(host, child.wait_with_output(), SCRIPT_TIMEOUT).await?;
    read_stdout(host, output)
}

pub async fn upload_file(upload: Upload<'_>) -> Result<String, RemoteError> {
    let mut command = build_ssh_command(upload.host, upload.script);
    command.stdin(Stdio::piped());
    let mut child = command.spawn().map_err(|source| RemoteError::SpawnSsh { source })?;
    if let Some(mut stdin) = child.stdin.take() {
        let written = stdin.write_all(upload.bytes).await;
        drop(stdin);
        if let Err(err) = written {
            let output = child.wait_with_output().await.ok();
            let reason = output.map_or_else(|| err.to_string(), |output| read_stderr(&output));
            return Err(RemoteError::SshFailed { host: upload.host.to_string(), reason });
        }
    }
    let output = wait_for_output(upload.host, child.wait_with_output(), UPLOAD_TIMEOUT).await?;
    read_stdout(upload.host, output)
}

pub(crate) fn build_ssh_command(host: &str, script: &str) -> Command {
    let mut command = Command::new("ssh");
    command
        .args(["-T", "-o", "BatchMode=yes", "-o", "ServerAliveInterval=15", "-o"])
        .arg(format!("ConnectTimeout={CONNECT_TIMEOUT_SECONDS}"))
        .arg("--")
        .arg(host)
        .arg(format!("sh -c {}", quote_shell(script)))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command
}

async fn wait_for_output(
    host: &str,
    output: impl Future<Output = std::io::Result<Output>>,
    limit: Duration,
) -> Result<Output, RemoteError> {
    match tokio::time::timeout(limit, output).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(source)) => Err(RemoteError::SpawnSsh { source }),
        Err(_) => Err(RemoteError::Timeout { host: host.to_string(), seconds: limit.as_secs() }),
    }
}

fn read_stdout(host: &str, output: Output) -> Result<String, RemoteError> {
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Err(RemoteError::SshFailed { host: host.to_string(), reason: read_stderr(&output) })
}

fn read_stderr(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let last_line = stderr.lines().rev().find(|line| !line.trim().is_empty());
    last_line.map_or_else(|| format!("exit status {}", output.status), |line| line.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quote_shell_escapes_single_quotes() {
        assert_eq!(quote_shell("echo hi"), "'echo hi'");
        assert_eq!(quote_shell("it's"), r"'it'\''s'");
    }
}
