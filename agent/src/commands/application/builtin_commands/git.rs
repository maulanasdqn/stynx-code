use stynx_core::errors::AppResult;

use crate::commands::application::command_registry::CommandRegistry;
use crate::commands::domain::CommandOutput;

use super::command_table::{BuiltinCommand, Reply, register_commands};

const GIT_COMMANDS: &[BuiltinCommand] = &[
    BuiltinCommand {
        name: "/branch",
        description: "Create or switch git branches",
        argument_hint: Some("[branch-name]"),
        reply: Reply::Local(run_branch_command),
    },
    BuiltinCommand {
        name: "/commit-push-pr",
        description: "Commit, push, and create a pull request",
        argument_hint: None,
        reply: Reply::Prompt(
            "Create a commit with a descriptive message, push to remote, and create a pull request",
        ),
    },
    BuiltinCommand {
        name: "/pr_comments",
        description: "Fetch PR comments",
        argument_hint: Some("[pr-number]"),
        reply: Reply::Local(run_pr_comments_command),
    },
    BuiltinCommand {
        name: "/tag",
        description: "Create a git tag",
        argument_hint: Some("[name]"),
        reply: Reply::Local(run_tag_command),
    },
    BuiltinCommand {
        name: "/stash",
        description: "Git stash operations",
        argument_hint: None,
        reply: Reply::Local(run_stash_command),
    },
];

pub(super) fn register(registry: &mut CommandRegistry) {
    register_commands(registry, GIT_COMMANDS);
}

fn run_branch_command(args: &str) -> AppResult<CommandOutput> {
    if args.is_empty() {
        let output = std::process::Command::new("git")
            .args(["branch", "--list"])
            .output()
            .map_err(|e| stynx_core::errors::AppError::Tool(e.to_string()))?;
        Ok(CommandOutput::Text(
            String::from_utf8_lossy(&output.stdout).to_string(),
        ))
    } else {
        let output = std::process::Command::new("git")
            .args(["checkout", args])
            .output()
            .map_err(|e| stynx_core::errors::AppError::Tool(e.to_string()))?;
        let text = if output.status.success() {
            format!("Switched to branch '{args}'")
        } else {
            String::from_utf8_lossy(&output.stderr).to_string()
        };
        Ok(CommandOutput::Text(text))
    }
}

fn run_pr_comments_command(args: &str) -> AppResult<CommandOutput> {
    if args.is_empty() {
        return Ok(CommandOutput::Text(
            "Usage: /pr_comments <pr-number>".to_string(),
        ));
    }
    let output = std::process::Command::new("gh")
        .args(["pr", "view", args, "--comments"])
        .output()
        .map_err(|e| stynx_core::errors::AppError::Tool(e.to_string()))?;
    let text = if output.status.success() {
        String::from_utf8_lossy(&output.stdout).to_string()
    } else {
        String::from_utf8_lossy(&output.stderr).to_string()
    };
    Ok(CommandOutput::Text(text))
}

fn run_tag_command(args: &str) -> AppResult<CommandOutput> {
    if args.is_empty() {
        let output = std::process::Command::new("git")
            .args(["tag", "--list"])
            .output()
            .map_err(|e| stynx_core::errors::AppError::Tool(e.to_string()))?;
        Ok(CommandOutput::Text(
            String::from_utf8_lossy(&output.stdout).to_string(),
        ))
    } else {
        let output = std::process::Command::new("git")
            .args(["tag", args])
            .output()
            .map_err(|e| stynx_core::errors::AppError::Tool(e.to_string()))?;
        let text = if output.status.success() {
            format!("Created tag '{args}'")
        } else {
            String::from_utf8_lossy(&output.stderr).to_string()
        };
        Ok(CommandOutput::Text(text))
    }
}

fn run_stash_command(args: &str) -> AppResult<CommandOutput> {
    let git_args = if args.is_empty() {
        vec!["stash"]
    } else {
        vec!["stash", args]
    };
    let output = std::process::Command::new("git")
        .args(&git_args)
        .output()
        .map_err(|e| stynx_core::errors::AppError::Tool(e.to_string()))?;
    let text = if output.status.success() {
        String::from_utf8_lossy(&output.stdout).to_string()
    } else {
        String::from_utf8_lossy(&output.stderr).to_string()
    };
    Ok(CommandOutput::Text(text))
}
