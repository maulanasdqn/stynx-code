use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};

use portable_pty::{CommandBuilder, MasterPty, PtySize};

use super::shells::{create_zsh_keys_dir, detect_shell, get_shell_args};

const READ_CHUNK: usize = 8192;
const MIN_CELLS: u16 = 2;
const HANGUP_SIGNAL: i32 = 1;

struct Session {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    input: Sender<Vec<u8>>,
    zdot: Option<PathBuf>,
}

pub struct TerminalSize {
    pub columns: u16,
    pub lines: u16,
}

pub struct ShellCallbacks<O, E> {
    pub on_output: O,
    pub on_exit: E,
}

pub struct ShellRequest<'a> {
    pub shell: Option<String>,
    pub cwd: &'a Path,
    pub size: TerminalSize,
}

#[derive(Default)]
pub struct TerminalRegistry {
    sessions: HashMap<u32, Session>,
    next_id: u32,
}

fn build_pty_size(size: &TerminalSize) -> PtySize {
    PtySize { rows: size.lines.max(MIN_CELLS), cols: size.columns.max(MIN_CELLS), pixel_width: 0, pixel_height: 0 }
}

fn format_missing(id: u32) -> String {
    format!("No terminal has the id {id}. Open a new terminal.")
}

impl TerminalRegistry {
    pub fn open<O, E>(&mut self, request: ShellRequest, callbacks: ShellCallbacks<O, E>) -> Result<u32, String>
    where
        O: Fn(Vec<u8>) + Send + 'static,
        E: FnOnce() + Send + 'static,
    {
        self.next_id += 1;
        let id = self.next_id;
        let shell = request.shell.filter(|shell| !shell.trim().is_empty()).unwrap_or_else(detect_shell);
        let pair = portable_pty::native_pty_system()
            .openpty(build_pty_size(&request.size))
            .map_err(|err| format!("Could not open a terminal: {err}"))?;
        let mut command = build_shell_command(&shell, request.cwd);
        let zdot = create_zsh_keys_dir(&shell, id);
        if let Some(dir) = &zdot {
            command.env("ZDOTDIR", dir);
        }
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|err| format!("Could not start {shell}: {err}. Check the SHELL variable."))?;
        drop(pair.slave);
        let writer = pair.master.take_writer().map_err(|err| err.to_string())?;
        let reader = pair.master.try_clone_reader().map_err(|err| err.to_string())?;
        let input = spawn_input_writer(writer);
        spawn_output_reader(reader, callbacks);
        self.sessions.insert(id, Session { master: pair.master, child, input, zdot });
        Ok(id)
    }

    pub fn write(&self, id: u32, bytes: &[u8]) -> Result<(), String> {
        let session = self.sessions.get(&id).ok_or_else(|| format_missing(id))?;
        session.input.send(bytes.to_vec()).map_err(|_| format!("The terminal {id} stopped. Open a new terminal."))
    }

    pub fn resize(&self, id: u32, size: &TerminalSize) -> Result<(), String> {
        let session = self.sessions.get(&id).ok_or_else(|| format_missing(id))?;
        session.master.resize(build_pty_size(size)).map_err(|err| err.to_string())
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
    let mut command = CommandBuilder::new(shell);
    command.args(get_shell_args(shell));
    command.cwd(cwd);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "Stynx");
    command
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

fn spawn_output_reader<O, E>(mut reader: Box<dyn Read + Send>, callbacks: ShellCallbacks<O, E>)
where
    O: Fn(Vec<u8>) + Send + 'static,
    E: FnOnce() + Send + 'static,
{
    std::thread::spawn(move || {
        let mut chunk = [0u8; READ_CHUNK];
        loop {
            match reader.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(count) => (callbacks.on_output)(chunk[..count].to_vec()),
            }
        }
        (callbacks.on_exit)();
    });
}

fn stop_session(mut session: Session) {
    #[cfg(unix)]
    if let Some(pid) = session.child.process_id() {
        unsafe extern "C" {
            // ste-ignore: C3.1
            fn killpg(pgrp: i32, sig: i32) -> i32;
        }
        let group = i32::try_from(pid).unwrap_or_default();
        unsafe {
            killpg(group, HANGUP_SIGNAL);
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

    const WAIT: Duration = Duration::from_secs(10);

    fn build_request(cwd: &Path) -> ShellRequest<'_> {
        ShellRequest { shell: Some("/bin/sh".into()), cwd, size: TerminalSize { columns: 80, lines: 24 } }
    }

    #[test]
    fn test_runs_a_shell_and_streams_output() {
        let dir = tempfile::tempdir().expect("the test folder exists");
        let (output_sender, output) = mpsc::channel::<Vec<u8>>();
        let (exit_sender, exit) = mpsc::channel::<()>();
        let mut registry = TerminalRegistry::default();
        let id = registry
            .open(
                build_request(dir.path()),
                ShellCallbacks {
                    on_output: move |bytes| {
                        let _ = output_sender.send(bytes);
                    },
                    on_exit: move || {
                        let _ = exit_sender.send(());
                    },
                },
            )
            .expect("the shell starts");
        registry.write(id, b"echo stynx-$((40+2))\nexit\n").expect("the shell takes input");
        exit.recv_timeout(WAIT).expect("the shell exits");
        let bytes: Vec<u8> = output.try_iter().flatten().collect();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("stynx-42"), "output was {text:?}");
        registry.close(id);
    }

    #[test]
    fn test_close_hangs_up_a_running_shell() {
        let dir = tempfile::tempdir().expect("the test folder exists");
        let (exit_sender, exit) = mpsc::channel::<()>();
        let mut registry = TerminalRegistry::default();
        let id = registry
            .open(
                build_request(dir.path()),
                ShellCallbacks {
                    on_output: |_| {},
                    on_exit: move || {
                        let _ = exit_sender.send(());
                    },
                },
            )
            .expect("the shell starts");
        registry.close(id);
        exit.recv_timeout(WAIT).expect("the shell exits");
        assert!(registry.write(id, b"echo\n").is_err());
    }
}
