use crate::commands::domain::CommandResult;

const MAX_DIFF_LINES: usize = 50;

pub async fn run_diff_command() -> CommandResult {
    let mut output = String::new();

    match run_git_diff(&["diff"]).await {
        Ok(result) => {
            let stdout = String::from_utf8_lossy(&result.stdout);
            append_diff_section(&mut output, "Unstaged changes:", &stdout);
        }
        Err(e) => {
            output.push_str(&format!("  \x1b[31m✗ git diff failed: {e}\x1b[0m\n"));
        }
    }

    match run_git_diff(&["diff", "--cached"]).await {
        Ok(result) => {
            let stdout = String::from_utf8_lossy(&result.stdout);
            append_diff_section(&mut output, "Staged changes:", &stdout);
        }
        Err(e) => {
            output.push_str(&format!("  \x1b[31m✗ git diff --cached failed: {e}\x1b[0m\n"));
        }
    }

    if output.is_empty() {
        output = "  \x1b[2mNo changes detected.\x1b[0m".into();
    }

    CommandResult::Output(output)
}

async fn run_git_diff(args: &[&str]) -> std::io::Result<std::process::Output> {
    tokio::process::Command::new("git")
        .args(args)
        .output()
        .await
}

fn append_diff_section(output: &mut String, title: &str, stdout: &str) {
    if stdout.is_empty() {
        return;
    }
    if !output.is_empty() {
        output.push('\n');
    }
    output.push_str(&format!("  \x1b[1m{title}\x1b[0m\n"));
    for line in stdout.lines().take(MAX_DIFF_LINES) {
        output.push_str(&format!("  \x1b[2m{line}\x1b[0m\n"));
    }
    if stdout.lines().count() > MAX_DIFF_LINES {
        output.push_str("  \x1b[2m... (truncated)\x1b[0m\n");
    }
}
