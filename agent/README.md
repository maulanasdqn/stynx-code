# stynx-agent

`stynx-agent` is the stynx agent: the engine, the sessions, the commands, and the app assembly.
It depends on `stynx-core`, `stynx-providers`, and `stynx-tools`.
The terminal app and the desktop app both use it.

## Modules

| Module | Contents |
|---|---|
| `engine` | `QueryEngine`, the agent loop. It streams a reply, runs the hooks, runs the tool calls, and keeps the undo stack. |
| `compact` | The compaction steps: `AutoCompactor`, `MicroCompactor`, `SessionMemoryCompactor`, and `FullCompactor`. |
| `permission` | The permission checkers. They apply the allow and deny rules and ask the user. |
| `sessions` | `FileSessionRepository` saves and loads the sessions of a workspace. |
| `commands` | The slash commands, the command parser, and the `@` file references. |
| `truncus` | The truncus memory service: recall of past sessions, capture of the current session, and the memory search tools. |
| `agent_tool` | The tools that give work to a sub-agent or an intern: `agent`, `explore`, `delegate_to_<name>`, and `delegate_to_all_interns`. |
| `interns`, `intern_tools`, `intern_registry` | The intern setup from the settings and the `.env` keys. The tools `intern_status`, `intern_wait`, and `intern_kill` for interns in the background. |
| `provider`, `keys` | The list of main providers, the choice of a provider, and the saved API keys. |
| `system_prompt`, `prompt_sections` | The system prompt and its parts. |
| `build` | `build_app` puts the provider, the tools, and the engines together. |
| `git` | `is_git_repo`, `load_git_branch`, and `load_git_status`. |
| `workspace_bridge` | The tool that sends a message to another workspace. |

## Use

```rust
use stynx_agent::{AppOptions, build_app};
use stynx_agent::engine::QueryEngine;
use stynx_agent::sessions::FileSessionRepository;
```

## Test

```sh
cargo test -p stynx-agent
```
