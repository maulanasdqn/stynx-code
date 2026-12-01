# Stynx Desktop (cross-platform)

A native GPUI app for the stynx engine, targeting macOS, Windows, and Linux.
It is one Rust binary: the UI is built with [GPUI](https://gpui.rs) through
[`gpui-kit`](https://gpui-kit.com) (GPUI plus the gpui-component library), and
it links `stynx-code-app` directly, so the app runs the same engine as the TUI
in one process. Engine work runs on a tokio runtime; engine events reach the
UI over a channel and are applied to GPUI entities on the main thread.

## Layout

- `src/domain/` — plain data types (UI events, session, git, LSP, MCP models).
- `src/application/` — UI-independent services: the engine session and
  dispatch loop, permission/question bridges, workspace file system, git,
  language servers, terminals (PTY), MCP registry and config, interns.
- `src/state/` — GPUI models: `AppState` (workspace, session, settings),
  `ChatState` (transcript, queue, attachments, references, file changes),
  `IdeState` (file tree, documents, git status, diagnostics), and pure helpers
  (tool titles, diffs, Q&A parsing, mentions, fuzzy matching).
- `src/ui/` — views: toolbar, sidebar, chat (transcript, composer, prompt
  cards), files-changed panel, and `ui/ide/` for Code mode.

## Chat mode

The agent conversation with workspaces, saved sessions, model and permission
controls, reference documents, interns, and a live diff panel for every file
the agent touches (select diff lines and quote them into the composer).

## Code mode (IDE)

Switch between Chat and Code with the toolbar control or ⌘⇧E. Code mode is a
lightweight IDE on the agent's workspace, ported from
[Koma](https://github.com/aula-id/koma) (see `THIRD_PARTY_NOTICES.md`):

- Explorer, editor tabs, quick open (⌘P), save (⌘S) guarded against on-disk
  changes; agent edits refresh open files.
- Syntax highlighting with built-in tree-sitter grammars (Rust, TypeScript,
  JavaScript, Python, Go, C/C++, Java, Kotlin, Swift, Ruby, PHP, HTML, CSS,
  JSON, TOML, YAML, Markdown, SQL, Bash and more).
- Search across files (⌘⇧F) with case and regex options.
- Integrated terminal (⌘\`) backed by a real PTY and `alacritty_terminal`.
- Source Control: stage, unstage, discard, commit, side-by-side diffs.
- Language servers: completions, hover, go to definition (⌘-click or F12),
  diagnostics, format document (⇧⌥F) and go to symbol (⌘⇧O). npm-based servers
  install into `~/.stynx/lsp` from Extensions → LSP.
- MCP marketplace: search the official registry and install servers into
  `.mcp.json` or `~/.claude/mcp.json` from Extensions → MCP.
- Interns: add, edit and remove delegate models and their API keys.
- Stynx Agent panel (⌘L): the same conversation, with the open file or the
  selected code attached as context.

The IDE is built the first time Code mode opens, so Chat stays light.

## Develop

```bash
cargo run -p stynx-code-desktop                 # opens the last workspace
cargo run -p stynx-code-desktop -- . --code     # open a folder, start in Code mode
cargo test -p stynx-code-desktop
```

No Node toolchain is needed. On macOS the Metal shaders are compiled at
runtime, so the Command Line Tools are enough (no full Xcode).

To check the UI without screen-recording access, the `dev-screenshot` feature
saves rendered frames of the real window and then quits:

```bash
STYNX_SCREENSHOT_DIR=/tmp/shots STYNX_SCREENSHOT_STEPS="chat,code,git,quick" \
  cargo run -p stynx-code-desktop --features dev-screenshot -- .
```

## Build installers

Packaging uses [cargo-packager](https://github.com/crabnebula-dev/cargo-packager)
with the config in `Cargo.toml` (`[package.metadata.packager]`):

```bash
cargo install cargo-packager --locked
cargo build --release -p stynx-code-desktop
cargo packager -p stynx-code-desktop --release   # .app/.dmg, .deb/.AppImage, or NSIS .exe per host OS
```

The `Desktop release` workflow builds and publishes these for every
`desktop-v*` tag.

## Platform notes

- Linux needs the GPUI system libraries: `libxkbcommon-x11`, `libwayland`,
  `libfontconfig`, `libx11-xcb` and a Vulkan driver.
- The engine's bash tool assumes a POSIX shell; on Windows run under WSL or
  Git Bash until a PowerShell adapter lands in `stynx-code-tools`.
