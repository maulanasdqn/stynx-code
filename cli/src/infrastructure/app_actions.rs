use std::sync::Arc;

use stynx_core::{Conversation, Role};

use super::skills::Skill;
use super::terminal::{BOLD, CYAN, DIM, RESET};

pub fn expand_with_pins(input: &str, pinned_files: &[String]) -> String {
    let mut s = super::command_extras::expand_at_mentions(input);
    for path in pinned_files {
        if let Ok(content) = std::fs::read_to_string(path) {
            s.push_str(&format!("\n\n<file path=\"{path}\">{content}</file>"));
        }
    }
    s
}

pub async fn save_session(repo: &Arc<dyn stynx_agent::sessions::SessionRepository>, c: &Conversation) {
    if let Err(e) = stynx_agent::sessions::save_session(repo, c).await {
        tracing::warn!("failed to save session: {e}");
    }
}

pub fn show_skills(skills: &[Skill]) {
    if skills.is_empty() {
        println!("  {DIM}No skills loaded. Add .md files to ~/.claude/skills/ or .claude/skills/{RESET}\n");
    } else {
        println!("  {BOLD}{CYAN}Skills{RESET}");
        for s in skills {
            let hint = s.argument_hint.as_deref().map(|h| format!(" {DIM}{h}{RESET}")).unwrap_or_default();
            println!("  {DIM}/{}{RESET}{hint}  {DIM}{}{RESET}", s.name, s.description);
        }
        println!();
    }
}

pub enum CopyError {
    NoResponse,
    MissingClipboardTool,
}

fn find_last_response(conversation: &Conversation) -> Option<String> {
    conversation.messages.iter().rev()
        .find(|m| m.role == Role::Assistant)
        .map(|m| m.content.iter().filter_map(|b| match b {
            stynx_core::ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        }).collect::<Vec<_>>().join("\n"))
}

fn spawn_clipboard_writer() -> std::io::Result<std::process::Child> {
    if cfg!(windows) {
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", "Set-Clipboard -Value $input"])
            .stdin(std::process::Stdio::piped())
            .spawn()
    } else {
        std::process::Command::new("sh")
            .arg("-c")
            .arg("xclip -selection clipboard 2>/dev/null || xsel --clipboard 2>/dev/null || pbcopy 2>/dev/null")
            .stdin(std::process::Stdio::piped())
            .spawn()
    }
}

pub fn copy_last_response(conversation: &Conversation) -> Result<(), CopyError> {
    use std::io::Write;
    let text = find_last_response(conversation).ok_or(CopyError::NoResponse)?;
    let mut child = spawn_clipboard_writer().map_err(|_| CopyError::MissingClipboardTool)?;
    if let Some(ref mut stdin) = child.stdin { let _ = stdin.write_all(text.as_bytes()); }
    let _ = child.wait();
    Ok(())
}
