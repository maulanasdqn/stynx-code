use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use stynx_core::errors::{AppError, AppResult};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::sync::mpsc;

use super::{PersistentShell, READ_CHUNK};

impl PersistentShell {
    pub(super) async fn spawn() -> AppResult<Self> {
        let mut child = Command::new("bash")
            .args(["--norc", "--noprofile"])
            .env("PS1", "")
            .env("PS2", "")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| AppError::Tool(format!("failed to spawn persistent shell: {e}")))?;

        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();

        let (tx, out_rx) = mpsc::unbounded_channel::<Vec<u8>>();
        Self::spawn_reader(stdout, tx.clone());
        Self::spawn_reader(stderr, tx);

        Ok(Self { stdin, out_rx, child, leftover: Vec::new() })
    }

    fn spawn_reader<R>(mut r: R, tx: mpsc::UnboundedSender<Vec<u8>>)
    where
        R: AsyncReadExt + Unpin + Send + 'static,
    {
        tokio::spawn(async move {
            let mut buf = vec![0u8; READ_CHUNK];
            loop {
                match r.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        if tx.send(buf[..n].to_vec()).is_err() {
                            return;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }

    pub(super) fn is_dead(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    pub(super) async fn run(&mut self, command: &str, timeout: Option<Duration>) -> AppResult<String> {
        let nonce = compute_nonce();
        let marker = format!("__STYNX_DONE_{nonce}__");

        self.write_command(command, &marker).await?;

        let needle = format!("\n{marker}:");
        let needle_bytes = needle.as_bytes();

        let mut buf = std::mem::take(&mut self.leftover);
        let deadline = timeout.map(|d| Instant::now() + d);
        let mut emitted = 0usize;

        loop {
            while let Ok(chunk) = self.out_rx.try_recv() {
                buf.extend_from_slice(&chunk);
            }

            if let Some(pos) = find_subslice(&buf, needle_bytes) {
                if pos > emitted {
                    stream_output(&buf[emitted..pos]);
                }
                let after = pos + needle_bytes.len();
                if let Some((text, leftover)) = parse_command_result(&buf, pos, after) {
                    self.leftover = leftover;
                    return Ok(text);
                }
            }

            let safe = buf.len().saturating_sub(needle_bytes.len().saturating_sub(1));
            if safe > emitted {
                stream_output(&buf[emitted..safe]);
                emitted = safe;
            }

            if let Some(d) = deadline {
                if Instant::now() >= d {
                    self.leftover = buf;
                    return Err(build_timeout_error(timeout));
                }
            }

            self.wait_for_output(&mut buf).await?;
        }
    }

    async fn write_command(&mut self, command: &str, marker: &str) -> AppResult<()> {
        let payload = format!(
            "{{\n{command}\n}} 2>&1\nprintf '\\n%s:%d\\n' '{marker}' $?\n"
        );
        self.stdin
            .write_all(payload.as_bytes())
            .await
            .map_err(|e| AppError::Tool(format!("shell write failed: {e}")))?;
        self.stdin.flush().await.ok();
        Ok(())
    }

    async fn wait_for_output(&mut self, buf: &mut Vec<u8>) -> AppResult<()> {
        match tokio::time::timeout(Duration::from_millis(40), self.out_rx.recv()).await {
            Ok(Some(chunk)) => buf.extend_from_slice(&chunk),
            Ok(None) => {
                self.leftover = std::mem::take(buf);
                return Err(AppError::Tool(
                    "persistent shell stdout closed unexpectedly".into(),
                ));
            }
            Err(_) => {}
        }
        Ok(())
    }
}

fn parse_command_result(buf: &[u8], pos: usize, after: usize) -> Option<(String, Vec<u8>)> {
    let nl_rel = buf[after..].iter().position(|&b| b == b'\n')?;
    let nl_abs = after + nl_rel;
    let exit_slice = &buf[after..nl_abs];
    let exit_code = std::str::from_utf8(exit_slice)
        .ok()
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(-1);
    let output_bytes = &buf[..pos];
    let text = String::from_utf8_lossy(output_bytes).into_owned();
    let leftover = buf[nl_abs + 1..].to_vec();
    if exit_code == 0 {
        return Some((if text.is_empty() { "(no output)".into() } else { text }, leftover));
    }
    Some((format!("{text}\n[exit {exit_code}]"), leftover))
}

fn build_timeout_error(timeout: Option<Duration>) -> AppError {
    let secs = timeout.map(|t| t.as_secs()).unwrap_or(0);
    AppError::Tool(format!(
        "command timed out after {secs}s. \
the persistent shell is now in an unknown state — consider running \
the command with background:true if it's a long-running process."
    ))
}

fn stream_output(bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    stynx_core::domain::tool_stream::emit(String::from_utf8_lossy(bytes).into_owned());
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn compute_nonce() -> String {

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    format!("{:032x}", now ^ (pid << 96))
}

