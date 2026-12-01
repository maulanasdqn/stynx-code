# stynx-tools

`stynx-tools` holds the tools that the stynx agent calls.
It depends on `stynx-core`.

Each tool implements the `Tool` trait of `stynx-core`.
`ToolRegistry` keeps the tools of one engine.

## Tools

The crate has 39 tools. Each row gives the tool names.

| Group | Tools |
|---|---|
| Files | `read`, `file_write`, `file_edit`, `notebook_edit` |
| Search | `glob`, `grep`, `tool_search` |
| Shell | `bash`, `powershell`, `repl` |
| Web | `web_fetch`, `web_search` |
| Lists | `todo_read`, `todo_write` |
| Tasks | `task_create`, `task_get`, `task_list`, `task_output`, `task_stop`, `task_update` |
| Schedule | `cron_create`, `cron_delete`, `sleep` |
| User | `ask_user_question`, `brief`, `send_message` |
| Modes | `enter_plan_mode`, `exit_plan_mode`, `enter_worktree`, `exit_worktree` |
| Teams | `team_create`, `team_delete` |
| MCP | `list_mcp_resources`, `read_mcp_resource` |
| Other | `config`, `lsp`, `remote_trigger`, `skill`, `synthetic_output` |

The `bash` tool keeps one shell open between calls.
It can also start background processes.

## MCP servers

`load_mcp_tools(cwd)` starts the MCP servers from these files:

- `.mcp.json` in the workspace
- `.claude/mcp.json` in the workspace
- `~/.claude/mcp.json`

It adds each server tool with the name `mcp__<server>__<tool>`.

## Use

```rust
use std::sync::Arc;
use stynx_tools::{BashTool, ReadTool, ToolRegistry};

let mut registry = ToolRegistry::new();
registry.register(Arc::new(BashTool::new()));
registry.register(Arc::new(ReadTool));
```

## Test

```sh
cargo test -p stynx-tools
```
