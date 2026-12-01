# stynx-code

`stynx-code` is the terminal app of stynx. Its binary is `stynx`.
It depends on all the library crates of the workspace.

See the [root README](../README.md) for the features, the settings, and the key bindings.

## Install

```sh
cargo install --path cli
```

## Modes

| Command | Mode |
|---|---|
| `stynx` | The interactive terminal UI. |
| `stynx -p "<prompt>"` | One prompt. The reply goes to stdout. |
| `echo "<prompt>" \| stynx` | Pipe mode. The prompt comes from stdin. |
| `stynx --json -p "<prompt>"` | One prompt with JSON output. |

Run `stynx --help` for all the flags.

## Modules

| Module | Contents |
|---|---|
| `main.rs` | The start sequence: flags, settings, provider, tools, engines, and session. |
| `engine_setup.rs` | The tool registry, the sub-agent tools, the interns, and the engines. |
| `provider_choice.rs` | The choice of the main provider. |
| `session_start.rs` | The session-start hooks, the banner, and the last session. |
| `logging.rs` | The trace log. The terminal UI writes it to `~/.stynx/logs/stynx.log`. |
| `infrastructure/` | The flags, the main loop, the slash commands, pipe and one-prompt modes, the skills, and `/intern-bench`. |
| `tui/` | The ratatui terminal UI: state, events, layout, render, widgets, dialogs, and themes. |

## Test

```sh
cargo test -p stynx-code
```
