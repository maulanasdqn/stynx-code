use stynx_core::errors::AppResult;
use stynx_core::{InterruptBehavior, PermissionLevel, Tool};
use serde_json::{Value, json};
use tokio::process::Command;

use super::output_text::format_command_output;

pub struct PowerShellTool;

impl PowerShellTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl Tool for PowerShellTool {
    fn name(&self) -> &str {
        "powershell"
    }

    fn description(&self) -> &str {
        "Execute a PowerShell command and return its output."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": {
                    "type": "string",
                    "description": "The PowerShell command to execute"
                },
                "timeout": {
                    "type": "integer",
                    "description": "Optional timeout in seconds"
                }
            },
            "required": ["command"]
        })
    }

    fn permission_level(&self) -> PermissionLevel {
        PermissionLevel::Dangerous
    }

    fn interrupt_behavior(&self) -> InterruptBehavior {
        InterruptBehavior::Cancel
    }

    async fn run(&self, input: Value) -> AppResult<String> {
        let command = input
            .get("command")
            .and_then(|v| v.as_str())
            .ok_or_else(|| stynx_core::errors::AppError::Tool("missing 'command' field".into()))?;

        let _timeout = input
            .get("timeout")
            .and_then(|v| v.as_u64());

        tracing::info!(command, "executing PowerShell");

        let program = if cfg!(target_os = "windows") {
            "powershell.exe"
        } else {
            "pwsh"
        };

        let output = Command::new(program)
            .arg("-Command")
            .arg(command)
            .output()
            .await
            .map_err(|e| stynx_core::errors::AppError::Tool(
                format!("failed to spawn {program}: {e}")
            ))?;

        Ok(format_command_output(&output))
    }
}
