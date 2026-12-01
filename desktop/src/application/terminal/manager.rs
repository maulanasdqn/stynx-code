use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};

use portable_pty::{CommandBuilder, MasterPty, PtySize};

use super::shells::{detect_shell, get_shell_args, create_zsh_keys_dir};

struct Session {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    input: Sender<Vec<u8>>,
    zdot: Option<PathBuf>,
}

#[derive(Default)]
pub struct TerminalRegistry {
    sessions: HashMap<u32, Session>,
    next_id: u32,
}

fn build_pty_size(cols: u16, rows: u16) -> PtySize {
    PtySize { rows: rows.max(2), cols: cols.max(2), pixel_width: 0, pixel_height: 0 }
}

impl TerminalRegistry {
    pub fn open<O, E>(
        &mut self,
        shell: Option<String>,
        cwd: &Path,
        cols: u16,
        rows: u16,
        on_output: O,
        on_exit: E,
    ) -> Result<u32, String>
    where
        O: Fn(Vec<u8>) + Send + 'static,
        E: FnOnce() + Send + 'static,
    {
        self.next_id += 1;
        let id = self.next_id;
        let shell = shell.filter(|s| !s.trim().is_empty()).unwrap_or_else(detect_shell);
        let pair = portable_pty::native_pty_system().openpty(build_pty_size(cols, rows)).map_err(|e| e.to_string())?;

        let mut cmd = build_shell_command(&shell, cwd);
        let zdot = create_zsh_keys_dir(&shell, id);
        if let Some(dir) = &zdot {
            cmd.env("ZDOTDIR", dir);
        }

        let child = pair.slave.spawn_command(cmd).map_err(|e| format!("failed to start {shell}: {e}"))?;
        drop(pair.slave);
        let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
        let reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;

        let input = spawn_input_writer(writer);
        spawn_output_reader(reader, on_output, on_exit);

        self.sessions.insert(id, Session { master: pair.master, child, input, zdot });
        Ok(id)
    }

    pub fn write(&self, id: u32, data: &[u8]) -> Result<(), String> {
        let session = self.sessions.get(&id).ok_or("terminal not found")?;
        session.input.send(data.to_vec()).map_err(|e| e.to_string())
    }

    pub fn resize(&self, id: u32, cols: u16, rows: u16) -> Result<(), String> {
        let session = self.sessions.get(&id).ok_or("terminal not found")?;
        session.master.resize(build_pty_size(cols, rows)).map_err(|e| e.to_string())
    }

    pub fn close(&mut self, id: u32) {
        if let Some(session) = self.sessions.remove(&id) {
            stop_session(session);
        }
    }

    pub fn close_all(&mut self) {
        for (_, session) in self.sessions.drain() {
            stop_session(session);
        }
    }
}

fn build_shell_command(shell: &str, cwd: &Path) -> CommandBuilder {
    let mut cmd = CommandBuilder::new(shell);
    cmd.args(get_shell_args(shell));
    cmd.cwd(cwd);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("TERM_PROGRAM", "Stynx");
    cmd
}

fn spawn_input_writer(mut writer: Box<dyn Write + Send>) -> Sender<Vec<u8>> {
    let (input, pending) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        for bytes in pending {
            if writer.write_all(&bytes).and_then(|()| writer.flush()).is_err() {
                break;
            }
        }
    });
    input
}

fn spawn_output_reader<O, E>(mut reader: Box<dyn Read + Send>, on_output: O, on_exit: E)
where
    O: Fn(Vec<u8>) + Send + 'static,
    E: FnOnce() + Send + 'static,
{
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => on_output(buf[..n].to_vec()),
            }
        }
        on_exit();
    });
}

fn stop_session(mut session: Session) {
    #[cfg(unix)]
    if let Some(pid) = session.child.process_id() {
        unsafe extern "C" {
            // ste-ignore: C3.1
            fn killpg(pgrp: i32, sig: i32) -> i32;
        }
        unsafe {
            killpg(pid as i32, 1);
        }
    }
    if let Some(dir) = session.zdot.take() {
        let _ = std::fs::remove_dir_all(dir);
    }
    std::thread::spawn(move || {
        let _ = session.child.kill();
        let _ = session.child.wait();
    });
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn test_runs_a_shell_and_streams_output() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let mut registry = TerminalRegistry::default();
        let id = registry
            .open(
                Some("/bin/sh".into()),
                dir.path(),
                80,
                24,
                move |bytes| {
                    let _ = tx.send(bytes);
                },
                move || {
                    let _ = done_tx.send(());
                },
            )
            .unwrap();
        registry.write(id, b"echo stynx-$((40+2))\nexit\n").unwrap();
        done_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let output: Vec<u8> = rx.try_iter().flatten().collect();
        let output = String::from_utf8_lossy(&output);
        assert!(output.contains("stynx-42"), "output was {output:?}");
        registry.close(id);
    }

    #[test]
    fn test_close_hangs_up_a_running_shell() {
        let dir = tempfile::tempdir().unwrap();
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let mut registry = TerminalRegistry::default();
        let id = registry
            .open(
                Some("/bin/sh".into()),
                dir.path(),
                80,
                24,
                |_| {},
                move || {
                    let _ = done_tx.send(());
                },
            )
            .unwrap();
        registry.close(id);
        done_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(registry.write(id, b"echo\n").is_err());
    }
}
