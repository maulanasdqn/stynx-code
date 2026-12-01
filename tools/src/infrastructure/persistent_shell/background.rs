use std::process::Stdio;
use std::sync::Arc;
use std::time::Instant;

use stynx_core::errors::{AppError, AppResult};
use tokio::io::AsyncReadExt;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use super::{BgProcess, MAX_BG_OUTPUT, READ_CHUNK, ShellRegistry};

impl ShellRegistry {
    pub async fn run_background(&self, command: &str) -> AppResult<String> {
        let handle = {
            let mut id_guard = self.next_bg_id.lock().await;
            let id = *id_guard;
            *id_guard += 1;
            format!("bg{id}")
        };

        let mut child = Command::new("bash")
            .arg("-c")
            .arg(command)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| AppError::Tool(format!("bg spawn failed: {e}")))?;

        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let output = Arc::new(Mutex::new(Vec::<u8>::new()));
        let exit = Arc::new(Mutex::new(None::<i32>));
        let child_arc = Arc::new(Mutex::new(Some(child)));

        spawn_bg_reader(stdout, output.clone());
        spawn_bg_reader(stderr, output.clone());

        spawn_exit_waiter(child_arc.clone(), exit.clone());

        let bg = BgProcess {
            cmd: command.to_string(),
            started_at: Instant::now(),
            output,
            exit,
            child: child_arc,
            last_read_pos: Arc::new(Mutex::new(0)),
        };
        self.background.lock().await.insert(handle.clone(), bg);
        Ok(handle)
    }

    pub async fn read_background_output(&self, handle: &str, full: bool) -> AppResult<String> {
        let guard = self.background.lock().await;
        let bg = guard
            .get(handle)
            .ok_or_else(|| AppError::Tool(format!("no background process '{handle}'")))?;
        let output = bg.output.lock().await;
        let exit = *bg.exit.lock().await;
        let mut pos_guard = bg.last_read_pos.lock().await;
        let start = if full { 0 } else { (*pos_guard).min(output.len()) };
        let text = String::from_utf8_lossy(&output[start..]).into_owned();
        *pos_guard = output.len();

        let elapsed = bg.started_at.elapsed().as_secs();
        let status = match exit {
            Some(c) if c == 0 => format!("[exit 0, ran {elapsed}s]"),
            Some(c) => format!("[exit {c}, ran {elapsed}s]"),
            None => format!("[running, {elapsed}s]"),
        };
        if text.is_empty() {
            Ok(format!("{status}  (no new output)"))
        } else {
            Ok(format!("{status}\n{text}"))
        }
    }

    pub async fn stop_background(&self, handle: &str) -> AppResult<String> {
        let guard = self.background.lock().await;
        let bg = guard
            .get(handle)
            .ok_or_else(|| AppError::Tool(format!("no background process '{handle}'")))?;
        let mut child_guard = bg.child.lock().await;
        if let Some(c) = child_guard.as_mut() {
            let _ = c.start_kill();
        }
        Ok(format!("killed {handle}"))
    }

    pub async fn list_background(&self) -> String {
        let guard = self.background.lock().await;
        if guard.is_empty() {
            return "no background processes".into();
        }
        let mut out = String::from("background processes:\n");
        for (k, v) in guard.iter() {
            let exit = *v.exit.lock().await;
            let elapsed = v.started_at.elapsed().as_secs();
            let state = match exit {
                Some(c) => format!("exit {c}"),
                None => "running".into(),
            };
            let cmd = extract_first_line(&v.cmd);
            let cmd = if cmd.len() > 80 { format!("{}…", &cmd[..79]) } else { cmd.to_string() };
            out.push_str(&format!("  {k:<6} [{state:<10}] {elapsed}s  $ {cmd}\n"));
        }
        out
    }
}

fn spawn_exit_waiter(child: Arc<Mutex<Option<Child>>>, exit: Arc<Mutex<Option<i32>>>) {
    tokio::spawn(async move {
        let code = {
            let mut g = child.lock().await;
            match g.as_mut() {
                Some(c) => c.wait().await.ok().and_then(|s| s.code()),
                None => None,
            }
        };
        *exit.lock().await = code;
    });
}

fn spawn_bg_reader<R>(mut r: R, output: Arc<Mutex<Vec<u8>>>)
where
    R: AsyncReadExt + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut buf = vec![0u8; READ_CHUNK];
        loop {
            match r.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    let mut g = output.lock().await;
                    g.extend_from_slice(&buf[..n]);
                    if g.len() > MAX_BG_OUTPUT {
                        let excess = g.len() - MAX_BG_OUTPUT;
                        g.drain(..excess);
                    }
                }
                Err(_) => break,
            }
        }
    });
}

fn extract_first_line(s: &str) -> &str {
    s.lines().next().unwrap_or(s)
}
