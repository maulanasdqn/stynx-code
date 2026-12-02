# stynx-desktop

`stynx-desktop` is the native desktop app of stynx for macOS, Windows, and Linux.
It is one Rust binary, `stynx-desktop`. It uses [GPUI](https://gpui.rs) through
[`gpui-kit`](https://gpui-kit.com), which adds the gpui-component library.

The app links `stynx-agent` directly. So it runs the same engine as the terminal app, in one process.
The engine runs on a tokio runtime. A channel sends the engine events to the UI.
The UI applies them to GPUI entities on the main thread.

## Layout

| Folder | Contents |
|---|---|
| `src/domain/` | Plain data types: UI events, session, git, LSP, and MCP models. |
| `src/application/` | Services with no UI: the engine session and its event loop, the permission and question bridges, `WorkspaceFiles` for the files and git of a local or remote workspace, language servers, the MCP registry and config, and interns. The PTY, file, and git code is in `stynx-remote`, so the daemon of a machine uses the same code. |
| `src/state/` | GPUI models: `AppState` (workspace, session, settings), `ChatState` (transcript, queue, attachments, references, file changes), and `IdeState` (file tree, documents, git status, diagnostics). Also pure functions for tool titles, diffs, Q&A forms, mentions, and fuzzy search. |
| `src/ui/` | The views: toolbar, sidebar, chat, the panel of changed files, the AI providers window in `ui/providers/`, the terminal of the selected machine in `ui/machine_terminal.rs` and `ui/remote_terminal/`, and `ui/ide/` for Code mode. |
| `src/runtime.rs`, `src/prefs.rs` | The tokio runtime, and the app preferences in `~/.stynx/desktop.json`. |

## Chat mode

Chat mode shows the agent conversation. It has workspaces, saved sessions, model and permission controls, reference documents, and interns.
A diff panel shows each file that the agent changes. You can select diff lines and quote them in the composer.

A terminal panel under the chat opens shells on the selected machine, in the selected folder. `` ⌘` `` shows or hides it. Code mode shows the same terminals in its bottom panel.

## Machines

The **Machines** section of the sidebar lists this computer and each host in `~/.ssh/config`. The app connects to each host over SSH when it starts.
Each row shows the platform and the stynx version of the machine. A green dot shows a machine with a live link. A gray dot shows a machine that does not answer. An orange dot shows a machine that needs a new stynx.

Click **Install** or **Update** to upload stynx to `~/.stynx/bin/stynx` on the machine. **Update** also shows when the machine has the same version with a different protocol number. Hold the pointer on a row to see the address or the error.
The refresh button connects to each machine again.

When a link stops, the row shows **Unreachable**. The app connects again after 5 seconds. If that fails, the delay increases to 15, 30, and 60 seconds. After the app connects again, it opens the agent and the terminals again.
The app also checks each unreachable machine again each minute.

Each workspace row shows its git branch, for This computer and for each machine. The app reads the branch from the `HEAD` file of the repository and watches that file. So the label changes when you change the branch in a terminal. A detached `HEAD` shows the short commit.

## AI providers

The plug button in the toolbar opens the AI providers window. The sidebar and the startup error also have a button for it.
The window lists 24 providers in 4 groups: connected, model labs, inference hosts, and local servers. A search field filters the list.
For each provider, you can do these tasks:

- Paste an API key. The app saves it in `~/.stynx/keys.json`.
- Change the base URL, or turn on a local server that needs no key.
- Select the default model from the suggestions, or type a model id.
- Click **Test connection** to load the model list of the provider.
- Click **Use as main agent** to start a new session with the provider.
- Click **Disconnect** to remove the saved key.

The app saves the other settings in the `providers` object of `~/.stynx/settings.json`.

## Code mode

Code mode is a small IDE on the workspace of the agent. The IDE starts the first time that you open Code mode, so Chat mode stays light.
Parts of Code mode come from [Koma](https://github.com/aula-id/koma). See `THIRD_PARTY_NOTICES.md`.

- Explorer, editor tabs, and quick open. A save fails when the file changed on disk. Agent edits reload the open files.
- Syntax colors from built-in tree-sitter grammars. The languages include Rust, TypeScript, JavaScript, Python, Go, C/C++, Java, Kotlin, Swift, Ruby, PHP, HTML, CSS, JSON, TOML, YAML, Markdown, SQL, Bash, and more.
- Search across files, with case and regex options.
- Terminals with a real PTY, through `alacritty_terminal`.
- Source control: stage, unstage, discard, commit, and diffs side by side.
- Language servers: completion, hover, go to definition, diagnostics, format document, and go to symbol. Extensions → LSP installs npm servers into `~/.stynx/lsp`.
- MCP marketplace: Extensions → MCP searches the official registry. It adds a server to `.mcp.json` or `~/.claude/mcp.json`.
- Interns: add, edit, and remove intern models and their API keys.
- Stynx Agent panel: the same conversation, with the open file or the selected code as context.

When you select another machine, Code mode shows the selected workspace of that machine. The explorer, the editor, search, and source control use the files and git of that machine. Language servers run only on This computer.
The IDE keeps the open tabs of each workspace. When you select a workspace again, its tabs come back, also the tabs with changes that you did not save.

## Shortcuts

On Windows and Linux, use Ctrl in place of ⌘.

| Key | Action |
|---|---|
| ⌘⇧E | Switch between Chat mode and Code mode. |
| ⌘N | Start a new session. |
| ⌘S | Save the file. |
| ⌘P | Open quick open. |
| ⌘⇧F | Search across files. |
| ⌘` | Show or hide the terminal. |
| ⌘L | Ask the agent about the file or the selection. |
| ⌘W | Close the tab. |
| ⌘⇧O | Go to a symbol. |
| ⇧⌥F | Format the document. |
| F12 or ⌘-click | Go to the definition. |
| Enter / Esc | Allow or deny a permission request. |

## Develop

```sh
cargo run -p stynx-desktop                 # open the last workspace
cargo run -p stynx-desktop -- . --code     # open a folder in Code mode
cargo test -p stynx-desktop
```

The app needs no Node toolchain. On macOS, GPUI compiles the Metal shaders at run time. So the Command Line Tools are enough, and you do not need Xcode.

The `dev-screenshot` feature saves frames of the real window as PNG files, and then the app stops.
Use it to check the UI without screen-recording access. Put a `;` between the steps:

```sh
STYNX_SCREENSHOT_DIR=/tmp/shots STYNX_SCREENSHOT_STEPS="chat;code;git;quick" \
  cargo run -p stynx-desktop --features dev-screenshot -- .
```

## Build installers

[cargo-packager](https://github.com/crabnebula-dev/cargo-packager) makes the installers.
Its config is in `Cargo.toml`, in `[package.metadata.packager]`.

```sh
cargo install cargo-packager --locked
cargo build --release -p stynx-desktop
cargo packager -p stynx-desktop --release   # .app/.dmg, .deb/.AppImage, or NSIS .exe for the host OS
```

The `Desktop release` workflow builds and publishes the installers for each `desktop-v*` tag.

## Platform notes

- On Linux, GPUI needs these system libraries: `libxkbcommon-x11`, `libwayland`, `libfontconfig`, `libx11-xcb`, and a Vulkan driver.
- The `bash` tool of the engine needs a POSIX shell. On Windows, run the app under WSL or Git Bash. `stynx-tools` has a `powershell` tool, but the app does not register it yet.
