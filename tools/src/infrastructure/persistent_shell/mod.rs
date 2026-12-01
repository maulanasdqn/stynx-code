use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use stynx_core::errors::{AppError, AppResult};
use tokio::process::{Child, ChildStdin};
use tokio::sync::Mutex;
use tokio::sync::mpsc;

mod background;
mod shell_session;

const MAX_BG_OUTPUT: usize = 1_000_000;
const READ_CHUNK: usize = 8192;

pub struct ShellRegistry {
    persistent: Mutex<Option<PersistentShell>>,
    background: Mutex<HashMap<String, BgProcess>>,
    next_bg_id: Mutex<u64>,
}

struct PersistentShell {
    stdin: ChildStdin,
    out_rx: mpsc::UnboundedReceiver<Vec<u8>>,
    child: Child,
    leftover: Vec<u8>,
}

struct BgProcess {
    cmd: String,
    started_at: Instant,
    output: Arc<Mutex<Vec<u8>>>,
    exit: Arc<Mutex<Option<i32>>>,
    child: Arc<Mutex<Option<Child>>>,
    last_read_pos: Arc<Mutex<usize>>,
}

impl ShellRegistry {
    pub fn new() -> Self {
        Self {
            persistent: Mutex::new(None),
            background: Mutex::new(HashMap::new()),
            next_bg_id: Mutex::new(1),
        }
    }

    pub async fn run_sync(&self, command: &str, timeout: Option<Duration>) -> AppResult<String> {
        if let Some(reason) = detect_interactive(command) {
            return Err(AppError::Tool(format!(
                "{reason}\n\
                The persistent shell has no TTY — interactive prompts will deadlock and corrupt the TUI. \
                Options: (a) use non-interactive flags (ssh: -o BatchMode=yes with key auth; sudo: -n with passwordless sudoers); \
                (b) pre-share the secret via env / config; (c) suggest the user runs `! <command>` themselves to handle the prompt interactively."
            )));
        }
        let mut guard = self.persistent.lock().await;
        let need_spawn = match guard.as_mut() {
            None => true,
            Some(s) => s.is_dead(),
        };
        if need_spawn {
            *guard = Some(PersistentShell::spawn().await?);
        }
        let result = guard.as_mut().unwrap().run(command, timeout).await;
        if let Err(AppError::Tool(ref msg)) = result {
            if msg.starts_with("command timed out") {
                tracing::warn!(command = %command, "bash command timed out, resetting persistent shell");
                *guard = None;
            }
        }
        result
    }
}

fn detect_interactive(command: &str) -> Option<String> {
    let trimmed = command.trim();
    let head = trimmed.split('|').next().unwrap_or("").trim();
    let mut tokens = head.split_whitespace();
    let Some(first) = tokens.next() else { return None; };
    let rest: Vec<&str> = tokens.collect();

    match first {
        "ssh" => detect_ssh_prompt(&rest),
        "scp" | "sftp" | "rsync" => detect_copy_prompt(first, &rest),
        "sudo" => detect_sudo_prompt(&rest),
        "passwd" | "su" | "login" => {
            Some(format!("blocked: `{first}` is interactive and cannot run in the persistent shell."))
        }
        "vim" | "vi" | "nvim" | "nano" | "emacs" | "less" | "more" | "top" | "htop" | "btop" | "watch" | "tmux" | "screen" | "man" => {
            Some(format!("blocked: `{first}` is a TUI/curses program and will deadlock the persistent shell."))
        }
        "mysql" | "psql" | "sqlite3" | "redis-cli" | "mongo" | "mongosh" => detect_repl_prompt(first, &rest),
        "gpg" | "ssh-keygen" | "ssh-add" => detect_passphrase_prompt(first, &rest),
        _ => None,
    }
}

fn detect_ssh_prompt(rest: &[&str]) -> Option<String> {
    let has_batchmode = rest.windows(2).any(|w| w[0] == "-o" && w[1].eq_ignore_ascii_case("BatchMode=yes"));
    let has_i_arg = rest.iter().any(|t| *t == "-i" || t.starts_with("-i") && t.len() > 2);
    if !has_batchmode && !has_i_arg {
        return Some("blocked: `ssh` without key auth or `-o BatchMode=yes` will hit a password prompt.".into());
    }
    None
}

fn detect_copy_prompt(first: &str, rest: &[&str]) -> Option<String> {
    let has_batchmode = rest.windows(2).any(|w| w[0] == "-o" && w[1].eq_ignore_ascii_case("BatchMode=yes"));
    if !has_batchmode && !rest.iter().any(|t| *t == "-i") {
        return Some(format!("blocked: `{first}` will prompt for a password without key auth or `-o BatchMode=yes`."));
    }
    None
}

fn detect_sudo_prompt(rest: &[&str]) -> Option<String> {
    let has_n = rest.iter().any(|t| *t == "-n" || *t == "--non-interactive");
    if !has_n {
        return Some("blocked: `sudo` without `-n` will prompt for a password.".into());
    }
    None
}

fn detect_repl_prompt(first: &str, rest: &[&str]) -> Option<String> {
    let has_command_flag = rest.iter().any(|t| matches!(*t, "-c" | "--command" | "-e" | "--execute"));
    if !has_command_flag {
        return Some(format!("blocked: `{first}` without `-c`/`-e` opens an interactive REPL that will deadlock."));
    }
    None
}

fn detect_passphrase_prompt(first: &str, rest: &[&str]) -> Option<String> {
    let has_batch = rest.iter().any(|t| *t == "--batch" || *t == "--pinentry-mode=loopback" || *t == "-N");
    if !has_batch {
        return Some(format!("blocked: `{first}` may prompt for a passphrase — pass `--batch` or `-N \"\"` if you know what you're doing."));
    }
    None
}
