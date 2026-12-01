use std::path::Path;

use crate::prompt_sections::Environment;

pub(super) fn is_rust_project(cwd: &str) -> bool {
    let cwd_path = Path::new(cwd);
    if cwd_path.join("Cargo.toml").exists() {
        return true;
    }
    if let Some(parent) = cwd_path.parent()
        && parent.join("Cargo.toml").exists() {
            return true;
        }
    false
}

pub(super) fn load_claude_md(cwd: &str) -> String {
    let mut contents = Vec::new();
    let cwd_path = Path::new(cwd);
    let home = resolve_home_dir();

    let mut dir = Some(cwd_path);
    while let Some(d) = dir {
        for name in &["CLAUDE.md", "MEMORY.md"] {
            let candidate = d.join(name);
            if candidate.is_file()
                && let Ok(text) = std::fs::read_to_string(&candidate) {
                    contents.push(text);
                }
        }
        for name in &["CLAUDE.md", "MEMORY.md"] {
            let dotclaude = d.join(".claude").join(name);
            if dotclaude.is_file()
                && let Ok(text) = std::fs::read_to_string(&dotclaude) {
                    contents.push(text);
                }
        }
        if d == home.as_path() {
            break;
        }
        dir = d.parent();
    }

    let home_dotclaude_claude = home.join(".claude").join("CLAUDE.md");
    let home_dotclaude_memory = home.join(".claude").join("MEMORY.md");
    for path in [home_dotclaude_claude, home_dotclaude_memory] {
        if path.is_file()
            && let Ok(text) = std::fs::read_to_string(&path)
                && !contents.iter().any(|c| c == &text) {
                    contents.push(text);
                }
    }

    contents.join("\n\n---\n\n")
}

fn resolve_home_dir() -> std::path::PathBuf {
    stynx_core::config::resolve_home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

pub fn build_environment(cwd: String, model_id: String) -> Environment {
    use crate::git::{load_git_status, is_git_repo};

    let platform = std::env::consts::OS.to_string();

    let shell = if cfg!(windows) {
        if std::env::var("PSModulePath").is_ok() {
            "powershell".to_string()
        } else {
            std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string())
        }
    } else {
        std::env::var("SHELL")
            .map(|s| {
                if s.contains("zsh") { "zsh".to_string() }
                else if s.contains("bash") { "bash".to_string() }
                else { s }
            })
            .unwrap_or_else(|_| "unknown".to_string())
    };

    let os_version = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/C", "ver"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_else(|_| platform.clone())
    } else {
        std::process::Command::new("uname")
            .args(["-sr"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_else(|_| platform.clone())
    };

    let is_git = is_git_repo(&cwd);
    let git_status = if is_git { load_git_status(&cwd) } else { None };

    Environment { cwd, is_git, platform, shell, os_version, model_id, git_status }
}
