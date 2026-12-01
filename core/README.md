# stynx-core

`stynx-core` holds the shared types, the error type, and the settings of stynx.
It depends on no other crate of the workspace. All the other crates depend on it.

## Modules

| Module | Contents |
|---|---|
| crate root (`domain`) | The traits `Provider`, `Tool`, `PermissionChecker`, and `ToolUI`. The message types `Message`, `ContentBlock`, `Conversation`, and `Role`. The stream types `StreamEvent`, `StopReason`, and `UsageStats`. The engine event type `EngineEvent`. The permission types `PermissionMode`, `PermissionDecision`, and `PermissionLevel`. |
| `errors` | The error type `AppError` and the alias `AppResult<T>`. `AppError` also converts to an HTTP response. |
| `config` | The settings types `Settings`, `HooksConfig`, `HookEntry`, `InternConfig`, and `PermissionSettings`. The function `load_config` and the platform functions `resolve_home_dir` and `detect_shell_command`. |

## Settings

`load_config` reads 2 files:

- `~/.stynx/settings.json`, the global settings.
- `.stynx/settings.json` in the current folder, the project settings.

The result has the permission rules and the hooks of both files.

## Use

```rust
use stynx_core::{Conversation, Message, Provider, Tool};
use stynx_core::errors::{AppError, AppResult};
use stynx_core::config::load_config;
```

## Test

```sh
cargo test -p stynx-core
```
