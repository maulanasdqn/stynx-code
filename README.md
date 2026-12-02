# stynx-code

An AI coding assistant for the terminal and the desktop.

```
 ____   _____ __   __ _   _ __  __
/ ___| |_   _|\ \ / /| \ | |\ \/ /
\___ \   | |   \ V / |  \| | \  /
 ___) |  | |    | |  | |\  | /  \
|____/   |_|    |_|  |_| \_|/_/\_\
            c o d e
```

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

The product is `stynx-code`. The command that you type is `stynx`.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/desktop-code-dark.png">
  <img alt="Stynx desktop app in Code mode: explorer, editor, terminal and the Stynx Agent panel" src="assets/screenshots/desktop-code-light.png">
</picture>

## What it is

stynx-code runs an AI agent that reads your request, calls tools, and writes the reply.
It uses the Claude API natively. It also uses 23 other providers through their OpenAI-compatible APIs, such as OpenAI, Google Gemini, xAI, Mistral, DeepSeek, Groq, OpenRouter, or a local Ollama server.
Any other server with an OpenAI-compatible API also works as a `custom` provider.
The agent runs tools that are safe together in parallel, and the other tools one after the other.
A permission system asks you before a tool runs, but only in the modes where you want it to ask.

- **Terminal UI**: a ratatui app with a command palette, a model picker, and a session list. It has 5 themes, mouse scroll, bracketed paste, `@` file mentions, a slash command popover, toasts, and a diff panel for file edits.
- **Interns**: Claude is the senior agent. Cheaper OpenAI-compatible models are interns. Each intern is a `delegate_to_<name>` tool, and an intern task can run in the background.
- **Permissions**: 4 modes (Normal, Auto-accept, Plan, and Bypass), allow and deny rules for each tool, and a confirmation dialog in the TUI.
- **Skills and commands**: a `.claude/skills/<name>/SKILL.md` folder or a `.claude/commands/<name>.md` file becomes a slash command.
- **Sessions**: stynx saves the sessions of each project in `~/.stynx-code/projects/<slug>/sessions/`.
- **Project memory**: stynx adds the `CLAUDE.md` and `MEMORY.md` files of the project and of `~/.claude/` to the system prompt.
- **Hooks**: `SessionStart`, `PreToolUse`, `PostToolUse`, and `Stop` run your shell commands.

> **About `.claude/` and `.stynx/`:** stynx-code reads some `.claude/` paths, such as skills, commands, MCP config, and credentials.
> So you can use it next to Claude Code. Its own settings, logs, and keys are in `~/.stynx/`. Its sessions are in `~/.stynx-code/`.

## Desktop

The native desktop app is in `desktop/`. It runs on macOS, Windows, and Linux from one Rust code base, with no webview and no Node toolchain.
It links `stynx-agent` directly. So the desktop app runs the same engine as the terminal app, in one process.
It has 2 modes. Use the toolbar or `⌘⇧E` to switch between them.

**Chat mode** shows the agent conversation. It has workspaces, sessions, model and permission controls, interns, and a diff panel for each file that the agent changes.

The **AI providers** window lists each provider. Open it with the plug button in the toolbar. In this window, you can paste an API key, change the base URL, and select the default model.
**Test connection** loads the model list of the provider. **Use as main agent** starts a new session with that provider.

The **Machines** section of the sidebar lists the hosts in `~/.ssh/config`. A green dot shows a machine with the current stynx. Click **Install** or **Update** to install stynx on a machine.
A gray dot and **Unreachable** show a machine that does not answer. The app connects to the machine again when it answers.

Click a machine to select it. The sidebar then shows the workspaces of that machine. **This computer** shows your local workspaces and sessions. Each workspace shows its git branch.

On another machine, **Add workspace** adds a folder of that machine. The **Agents** section lists the agents in the selected folder and shows if each agent works, waits for you, or is idle.
Click **New agent** and send a message to start an agent on that machine. You can send messages, answer permission prompts, and stop the turn. The row of each machine shows how many agents work or wait for you.

To open a terminal on the selected machine, click the terminal button in the toolbar or press `` ⌘` ``. The terminal opens under the chat and starts in the selected folder. On **This computer**, it is a local shell in the workspace.
In Code mode, `` ⌘` `` also opens the terminals of the selected machine. Code mode and Chat mode show the same terminals.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/desktop-chat-dark.png">
  <img alt="Stynx desktop app in Chat mode" src="assets/screenshots/desktop-chat-light.png">
</picture>

**Code mode** is an IDE with the agent next to it. It has an explorer, editor tabs, quick open, tree-sitter syntax colors, and search across files.
It also has PTY terminals, git, language servers, an MCP marketplace, and an intern editor.
See [`desktop/README.md`](desktop/README.md) for the full feature list and the shortcuts.

```bash
cargo run -p stynx-desktop -- .             # open this folder
cargo install cargo-packager --locked
cargo build --release -p stynx-desktop
cargo packager -p stynx-desktop --release   # an installer for the host OS
```

Parts of Code mode come from [Koma](https://github.com/aula-id/koma) (Apache-2.0). See `desktop/THIRD_PARTY_NOTICES.md`.

## Install

```bash
# from source
git clone https://github.com/maulanasdqn/stynx-code
cd stynx-code
cargo install --path cli

# with nix
nix develop
cargo build --release -p stynx-code
./target/release/stynx
```

The installed binary is **`stynx`**.
The Nix shell gives Rust, pkg-config, OpenSSL, and libiconv. That is enough for the terminal app. The desktop app needs more system libraries on Linux.

## Quickstart

```bash
# the interactive TUI (the main mode)
stynx

# one prompt
stynx -p "find every TODO comment under src/ and group by file"

# pipe mode: stdin is the prompt
echo "explain this file" | stynx

# JSON output for scripts
stynx --json -p "list files modified in the last commit"

# use a specific main provider (this overrides main_provider in the settings)
stynx --provider deepseek
```

| Flag | Use |
|---|---|
| `-p, --prompt <text>` | Send one prompt and print the reply. |
| `-m, --model <name>` | Use this model. |
| `--provider <name>` | Use this main provider: an id from the [provider table](#providers), such as `claude`, `openai`, `gemini`, or `ollama`, or an intern name. |
| `--json` | Print JSON in place of text. |
| `--max-turns <n>` | Set the maximum number of agent turns. |
| `--effort <level>` | Set the effort: `low`, `medium`, `high`, or `max`. This also turns on thinking. |
| `--thinking-budget <n>` | Set the thinking budget in tokens. |
| `--system <text>` | Replace the system prompt. |
| `--verbose` | Write more log lines. |

## Configuration

### Anthropic credentials

stynx uses the first credential that it finds, in this order:

1. The `ANTHROPIC_API_KEY` environment variable.
2. The Claude Code OAuth token in the macOS Keychain (`Claude Code-credentials`).
3. `~/.stynx/.credentials.json`, then `~/.claude/.credentials.json`.
4. `env.ANTHROPIC_AUTH_TOKEN` in `~/.stynx/settings.json`.
5. The `OPENROUTER_API_KEY` environment variable.

### Providers

A provider is connected when stynx finds its API key. A local provider, such as Ollama, needs no key. Turn it on with `"enabled": true` in the settings, or in the desktop app.
Each connected provider is a choice for the main agent. stynx reads the key from the environment, from `.env`, or from `~/.stynx/keys.json`. The desktop app writes to `keys.json`.

| Id | Provider | API key variable |
|---|---|---|
| `claude` | Anthropic (native API) | `ANTHROPIC_API_KEY`, or a Claude login |
| `openai` | OpenAI | `OPENAI_API_KEY` |
| `gemini` | Google Gemini | `GEMINI_API_KEY` |
| `xai` | xAI | `XAI_API_KEY` |
| `mistral` | Mistral AI | `MISTRAL_API_KEY` |
| `deepseek` | DeepSeek | `DEEPSEEK_API_KEY` |
| `qwen` | Qwen (Alibaba Cloud Model Studio) | `QWEN_API_KEY` |
| `moonshot` | Moonshot AI (Kimi) | `MOONSHOT_API_KEY` |
| `zai` | Z.ai (GLM) | `ZAI_API_KEY` |
| `minimax` | MiniMax | `MINIMAX_API_KEY` |
| `mimo` | Xiaomi MiMo | `MIMO_API_KEY` |
| `openrouter` | OpenRouter | `OPENROUTER_API_KEY` |
| `vercel` | Vercel AI Gateway | `AI_GATEWAY_API_KEY` |
| `groq` | Groq | `GROQ_API_KEY` |
| `cerebras` | Cerebras | `CEREBRAS_API_KEY` |
| `together` | Together AI | `TOGETHER_API_KEY` |
| `fireworks` | Fireworks AI | `FIREWORKS_API_KEY` |
| `deepinfra` | DeepInfra | `DEEPINFRA_API_KEY` |
| `huggingface` | Hugging Face Inference Providers | `HF_TOKEN` |
| `nvidia` | NVIDIA NIM | `NVIDIA_API_KEY` |
| `azure` | Azure OpenAI (needs `base_url`) | `AZURE_OPENAI_API_KEY` |
| `ollama` | Ollama (local) | none |
| `lmstudio` | LM Studio (local) | none |
| `custom` | Any OpenAI-compatible server (needs `base_url`) | `CUSTOM_API_KEY`, optional |

The `providers` object of `settings.json` changes the defaults of a provider:

```json
{
  "providers": {
    "openai": { "model": "gpt-5" },
    "ollama": { "enabled": true, "model": "qwen3-coder" },
    "azure": { "base_url": "https://my-resource.openai.azure.com/openai/v1", "model": "my-gpt-5-deployment" },
    "custom": { "enabled": true, "base_url": "http://localhost:8000/v1", "model": "my-model" }
  }
}
```

- `model` sets the default model. For Azure OpenAI, the model is the name of your deployment.
- `base_url` replaces the base URL of the catalog. The `<ID>_BASE_URL` variable, such as `GROQ_BASE_URL`, also does this.
- `api_key_env` reads the key from a different variable.
- `enabled` turns on a provider that needs no key.

The `<ID>_MODEL` variable, such as `GEMINI_MODEL`, sets the default model when the settings do not.

### Interns (OpenAI-compatible providers)

You can configure many interns at the same time, from one provider or from different providers.
Each intern becomes its own `delegate_to_<name>` tool, and the senior model selects from them.

**Option 1: the `.env` shorthand.** You do not need to edit `settings.json`.

```bash
# DeepSeek (legacy single-intern shortcut)
DEEPSEEK_API_KEY=sk-...
INTERN_MODEL=deepseek-chat                    # optional (DEEPSEEK_MODEL also accepted)

# OpenRouter: declare multiple interns via name:model pairs
OPENROUTER_API_KEY=sk-or-...
OPENROUTER_INTERNS=qwen-coder:qwen/qwen3-coder,haiku:anthropic/claude-haiku-4.5,kimi:moonshotai/kimi-k2,gemini-flash:google/gemini-2.5-flash,mimo:mimo-v2.5-pro

# Qwen / Alibaba DashScope (auto-registers a "qwen" intern; multi via QWEN_INTERNS)
QWEN_API_KEY=sk-...
QWEN_MODEL=qwen-plus                         # optional; qwen-max / qwen-turbo / qwen3-coder-plus
# QWEN_INTERNS=qwen-max:qwen-max,qwen-coder:qwen3-coder-plus

# Xiaomi MiMo (standalone provider)
MIMO_API_KEY=sk-...
MIMO_BASE_URL=https://api.xiaomimimo.com/v1
MIMO_MODEL=mimo-v2.5-pro
```

**Option 2: the `interns` array in `settings.json`.** This option gives you full control.

```json
{
  "interns": [
    {
      "name": "deepseek",
      "provider": "deepseek",
      "model": "deepseek-chat",
      "description": "Cheap general-purpose intern; good for boilerplate and mechanical refactors."
    },
    {
      "name": "qwen-coder",
      "provider": "openrouter",
      "model": "qwen/qwen3-coder",
      "description": "Coding specialist; strong at multi-file edits."
    },
    {
      "name": "qwen-max",
      "provider": "qwen",
      "model": "qwen-max",
      "description": "Complex features, architecture, hard bugs."
    },
    {
      "name": "haiku",
      "provider": "openrouter",
      "model": "anthropic/claude-haiku-4.5",
      "description": "Fast, well-balanced general intern."
    },
    {
      "name": "kimi",
      "provider": "openrouter",
      "model": "moonshotai/kimi-k2",
      "description": "Strong reasoning and long-context tasks."
    },
    {
      "name": "gemini-flash",
      "provider": "openrouter",
      "model": "google/gemini-2.5-flash",
      "description": "Boilerplate, simple edits, formatting."
    },
    {
      "name": "mimo",
      "provider": "openrouter",
      "model": "mimo-v2.5-pro",
      "description": "Mechanical edits, grep/glob grunt work."
    },
    {
      "name": "local",
      "provider": "custom",
      "base_url": "http://localhost:11434/v1",
      "api_key_env": "OLLAMA_API_KEY",
      "model": "qwen2.5-coder:32b",
      "description": "Local Ollama intern; free but slower."
    }
  ]
}
```

The `provider` value of an intern in `settings.json` can be each id of the [provider table](#providers), except `claude`.
The intern gets the base URL and the key variable of that provider. The `base_url` and `api_key_env` fields of the intern replace them.
A `custom` intern needs `base_url`. A local intern, such as `ollama`, needs no key.

Copy `.env.example` to `.env`, and then add your API keys. `stynx` loads `.env` when it starts. Add `.env` to your `.gitignore`.

The `<PROVIDER>_BASE_URL` variables, such as `DEEPSEEK_BASE_URL`, `QWEN_BASE_URL`, and `MIMO_BASE_URL`, change the base URL of the `.env` interns. They also change the base URL of the main provider with that id, and of a `settings.json` intern with no `base_url`.

At launch, stynx shows this line for each intern that it resolved:

```
· intern ready: <name> (<provider> / <model>)
```

stynx skips an intern that has no API key, and writes a `WARN` line to the log.

### Settings file

stynx merges `~/.stynx/settings.json` (global) and `.stynx/settings.json` (project). The result has the permission rules and the hooks of both files. Example:

```json
{
  "model": "claude-sonnet-4-6",
  "main_provider": "claude",
  "max_turns": 200,
  "max_tokens": 8192,
  "effort": "medium",
  "commit_attribution": false,
  "interns": [
    { "name": "deepseek", "provider": "deepseek", "model": "deepseek-chat" }
  ],
  "permissions": {
    "allow": ["bash(cargo *)", "read"],
    "deny":  ["bash(rm -rf*)"]
  },
  "hooks": {
    "SessionStart":  [{ "command": "scripts/session-start.sh" }],
    "PreToolUse":    [{ "matcher": "file_write", "command": "scripts/check.sh" }],
    "PostToolUse":   [{ "command": "scripts/audit.sh" }]
  }
}
```

- A permission rule is a tool name, such as `read`, or a tool name with a pattern, such as `bash(cargo *)`.
- `commit_attribution: false` is the default. It tells the assistant to write commits with no AI attribution: no `Co-Authored-By:` trailer and no `🤖 Generated with …` line. Set it to `true` to keep the attribution.
- `main_provider` selects the provider of the senior agent. If you have more than 1 provider and this field is empty, stynx asks you at startup and saves your choice. The `--provider` flag overrides it.
- `providers` changes the base URL, the model, or the key variable of a provider. See [Providers](#providers).
- `max_turns` sets the turn limit of the terminal app. The desktop app always uses 200.

Run `/config` in a session to see the merged settings.

### Environment variables

| Variable | Use |
|---|---|
| `STYNX_MAIN_PROVIDER` | The main provider, if no flag or setting gives it. |
| `MODEL` | The model of the main provider. |
| `CLAUDE_CODE_EFFORT_LEVEL` | The effort level. |
| `STYNX_TRUST_HOOKS` | Set it to `1` to run hooks in each folder. |
| `STYNX_SUBAGENT_TIMEOUT_SECS`, `INTERN_TIMEOUT_SECS` | The time limit of a sub-agent or intern task. The default is 600 seconds. |
| `TRUNCUS_URL`, `TRUNCUS_TOKEN` | The address and token of the truncus memory service. |
| `STYNX_REMOTE_BINARY_DIR` | A folder with your own builds for `stynx remote install`, as `<target>/stynx`. |

## Keys

| Key | Action |
|---|---|
| `Enter` | Send the message. During a reply, the message waits in a queue. |
| `Shift+Enter`, `Alt+Enter`, `Ctrl+J`, `\` then `Enter` | Add a new line. |
| `Esc` | Stop the reply, or close the slash command popover. |
| `Ctrl+P` | Open the command palette. |
| `Ctrl+S` | Open the session list. |
| `Ctrl+M` | Open the model picker. |
| `Ctrl+T` | Focus the diff panel (`j`/`k` scroll, `Esc`). |
| `Shift+Tab` | Go to the next permission mode. |
| `Shift+↑/↓` | Go to the previous or next prompt in the history. |
| `↑/↓` | Scroll 3 lines when the input is empty. |
| `PgUp/PgDn` | Scroll 20 lines. |
| `Ctrl+Alt+U/D` | Scroll half a page. |
| `Ctrl+V` | Paste from the clipboard. |
| `Ctrl+A/E/U/W`, `Alt+←/→` | Edit the input line. |
| `Tab` or `→` | Complete the slash command. |
| `@` | Open the file mention picker. |
| `/` | Open the slash command popover. |
| `Ctrl+C` | Quit. Confirm with `y` or `Enter`. |

Many terminals send `Ctrl+M` as `Enter` and `Shift+Enter` as `Enter`. These 2 keys work only in a terminal with the kitty keyboard protocol.
The mouse wheel scrolls in each terminal with mouse capture.
The sidebar shows the session, the token use, the cost, the changed files, and the diff panel. It shows only when the terminal is wider than 100 columns.
A large paste becomes a `[Pasted N lines, M chars]` token in the input.

## Slash commands

```
/help                 show this help
/status               git status
/doctor               check the environment
/version              show stynx version
/clear                clear the conversation
/compact              summarize older turns to free up context
/cost                 show token usage and cost
/quit, /exit          exit

/model [name]         switch model
/fast                 toggle fast (haiku) mode
/effort low|medium|high|max    set effort
/think                toggle extended thinking

/mode                 cycle permission mode
/plan [task]          toggle plan mode (read-only tools only)
/usage                show plan limits (OAuth only)

/diff                 show git diff
/review               review the current diff
/commit               generate a commit message
/memory               show CLAUDE.md
/add <path>           pin a file to every message
/files                list the pinned files

/skills                    list available skills
/intern <task>             hand work to the first intern
/intern <name> <task>      hand work to a specific intern by name
/intern-bench [name]       benchmark & rank interns by capability (alias: /bench)

/session [id]         open the session list, or load a session by id
/rewind [n]           remove last n exchanges
/export               write transcript to disk
/copy                 copy last response to clipboard

/config               show merged config
/permissions          show allow / deny rules
```

The command palette (`Ctrl+P`) has more actions: new, rename, and export session, switch the theme, and show the status.

> stynx uses `CLAUDE.md`, not `STYNX.md`, for the project memory. So stynx and Claude Code share the same file.

## Intern mode in 30 seconds

```bash
# .env: a quick mix of providers
DEEPSEEK_API_KEY=sk-...
OPENROUTER_API_KEY=sk-or-...
OPENROUTER_INTERNS=qwen-coder:qwen/qwen3-coder,haiku:anthropic/claude-haiku-4.5,kimi:moonshotai/kimi-k2,gemini-flash:google/gemini-2.5-flash,mimo:mimo-v2.5-pro
```

```
> refactor every println! in src/foo.rs to tracing::info!; hand it to the qwen-coder intern
```

The senior model (Claude) calls `delegate_to_qwen-coder`, or a different intern tool, with a short task.
The intern has a small tool set: `bash`, `read`, `file_write`, `file_edit`, `glob`, and `grep`. It cannot start more sub-agents.
The intern returns `Summary / Files changed / Output`. Then the senior model reviews the result and uses it.

Call an intern directly:

```
/intern                                                # show available interns
/intern list every public function and one-line them    # picks the first intern
/intern qwen-coder write a unit test for util::strip_ansi
```

With more than 1 intern, the senior model selects an intern from the `description` of each tool.
So write a description that says what each intern does well, such as speed, cost, or a specialty.
The conversation shows the intern transcript as a system message, with its tool calls.
With 2 or more interns, the `delegate_to_all_interns` tool sends one task to all of them.

### Background mode

For a long or uncertain task, the senior model can give the task to an intern in the background:

```jsonc
// delegate without blocking: returns a handle immediately
{"task": "refactor every println! to tracing", "background": true}
// → {"handle": "intern-1", "intern": "qwen-coder", "status": "spawned"}

// check progress (non-blocking)
{"handle": "intern-1"}                 // intern_status

// block until done (or timeout)
{"handle": "intern-1", "max_wait_secs": 120}  // intern_wait

// abort a runaway intern
{"handle": "intern-1"}                 // intern_kill
```

### Benchmark the interns

To see which intern does the best work, run the built-in benchmark:

```
/intern-bench                 # benchmark every configured intern
/intern-bench qwen-coder      # benchmark just one
```

The benchmark gives each intern the same 6 tasks: code, debug, an algorithm, reasoning, instructions, and a refactor.
The main model then scores each answer from 0 to 10 against a rubric for the task. The benchmark also measures the time of each run.
You get a ranked leaderboard and a score matrix for each task:

```
🏁 Intern Benchmark — 3 intern(s) × 6 tasks

Leaderboard (avg score, then speed):
  🥇 #1  deepseek    8.5/10   pass 6/6     42.3s
  🥈 #2  qwen-coder  7.2/10   pass 5/6     55.1s
  🥉 #3  mimo        5.0/10   pass 4/6     88.0s
```

The full report goes to `.stynx/intern-bench.md`, with the note of the judge for each task.
The benchmark blocks the UI, so a permission prompt would stop it. So the benchmark uses Auto-accept mode, and then sets your old permission mode again.

## Remote machines

stynx can install itself on your other machines over SSH. It uses the hosts in `~/.ssh/config`, your SSH keys, and your SSH agent. It opens no port.

```bash
stynx remote list                   # each SSH host, its platform, and its stynx version
stynx remote install raspi legion   # install or update stynx on these hosts
```

The install puts the binary in `~/.stynx/bin/stynx` on each machine. It needs no root access and no Rust toolchain on the machine.
There are builds for Linux (x64 and ARM64) and macOS (Apple silicon and Intel). The Linux builds have static links, so they also run on NixOS.
The install downloads the build of your stynx version from the GitHub release. To use your own builds, see [`remote/README.md`](remote/README.md).

### Agents on other machines

Each machine runs a `stynx serve` daemon. The daemon keeps the agents of that machine. An agent continues its work when you close the desktop app or when the SSH connection stops.

```bash
stynx remote agents                 # the agents on each SSH host, with their state
```

The desktop app connects with `ssh <host> stynx serve --stdio`. This command starts the daemon if it does not run. The daemon listens on the Unix socket `~/.stynx/serve.sock`, so only your user can connect to it.

The daemon keeps the workspace list of its machine in `~/.stynx/workspaces.json`. The first list comes from the recent workspaces of the desktop app on that machine.

Each agent is a separate process in its own folder. It uses the providers and the API keys of that machine. Log in on the machine, or set the keys there, before you start an agent.
If the version or the protocol number of a daemon is different, the app stops the daemon and starts the installed binary. This stops the agents and the terminals of that daemon. If the installed binary is also different, the row of the machine shows **Update**.

The workspace list of the daemon has the git branch of each workspace. The daemon watches the `HEAD` file of each workspace, and it sends the list again when a branch changes.

The daemon also keeps the terminals of its machine. A terminal continues to run when you close the app. When you open the terminal again, it shows the last 1 MiB of its output, then the new output.

In Code mode, the explorer, the editor, search, quick open, and source control use the selected workspace of the selected machine. The daemon reads and saves the files and runs git on that machine. It also sends the paths of changed files, so open files reload when an agent or a terminal changes them. Language servers run only on This computer.

On Linux, the proxy starts the daemon in a systemd user scope when it can. So the daemon continues to run after the SSH session stops, also on systems that stop user processes at logout, such as SteamOS. These systems also need lingering for your user. To turn it on, run `loginctl enable-linger` on the machine.

## Terminal sessions

`bash` is a **persistent shell**. The first call starts a `bash --norc --noprofile` process, and all the next calls use the same shell.
So `cd`, `export`, sourced files, and functions stay from one call to the next.
The shell blocks interactive programs, such as `vim`, a bare REPL, or `ssh` without `BatchMode`.

For a long process, such as a dev server, a watcher, or a log tail, use `background: true`:

```jsonc
// start a dev server
{"command": "bun run dev", "background": true}        // → "started background process 'bg1'"

// check on it (only new output since last read)
{"status": "bg1"}                                     // → "[running, 12s]\n..."

// read everything it has emitted
{"status": "bg1", "full": true}

// see all background processes
{"list": true}

// stop it
{"kill": "bg1"}
```

A foreground command stops after 120 seconds. To change the limit, use `"timeout": <secs>`.
For a longer command, use `background: true`. After a foreground timeout, the state of the persistent shell is unknown.

## Hooks

Configure the hooks under `hooks` in `settings.json`. stynx runs the `command` of each hook with `sh -c`.

- `SessionStart` runs one time when a session starts.
- `PreToolUse` runs before each tool call. A non-zero exit stops the tool call.
- `PostToolUse` runs after each tool call.
- `Stop` runs when the assistant ends a turn.

A hook gets the environment variables `CLAUDE_TOOL_NAME` and `CLAUDE_TOOL_INPUT`. A `PostToolUse` hook also gets `CLAUDE_TOOL_OUTPUT`.
The optional `matcher` selects `PreToolUse` and `PostToolUse` hooks by a part of the tool name.
The TUI and the desktop app do not show the hook output. The `-p` mode and pipe mode write it to stderr.

stynx runs hooks only in a trusted folder. To trust one folder, add its path as a line in `~/.stynx/trusted_hook_projects`.
To trust all folders, set `STYNX_TRUST_HOOKS=1`.

## Tools

Both apps register these tools:

- **Files**: `read`, `file_write`, `file_edit`
- **Search**: `glob`, `grep`
- **Shell**: `bash` (persistent session)
- **Web**: `web_fetch`, `web_search`
- **Lists**: `todo_read`, `todo_write`
- **User**: `ask_user_question`, `exit_plan_mode`
- **Sub-agents**: `agent`, `explore`
- **Interns**: `delegate_to_<name>`, `delegate_to_all_interns`, `intern_status`, `intern_wait`, `intern_kill`
- **MCP**: one `mcp__<server>__<tool>` tool for each tool of each MCP server

stynx starts the MCP servers from `.mcp.json`, `.claude/mcp.json`, and `~/.claude/mcp.json`.
The desktop app also registers `message_workspace`. When you configure truncus, it also registers the truncus memory tools.
`stynx-tools` has more tools that the apps do not register yet. See [`tools/README.md`](tools/README.md).

## How it works

### Engine loop

The `QueryEngine` runs up to N turns. The default is 200, and `max_turns` changes it. Each turn has these steps:

1. Send the conversation to the provider. In plan mode, send only the read-only tools.
2. Stream the response and get the tool calls.
3. Run the pre-tool hooks for each tool.
4. Run the tools that are safe together in parallel with `tokio::spawn`. Run the other tools one after the other.
5. Run the post-tool hooks and collect the results.
6. Add the results to the conversation.
7. If the model called tools, start the next turn. If the model stopped, return.

### Context compaction

Above 70% of the context window, the engine shortens old tool results.
If the conversation is still above 85%, the engine sends a text summary of the conversation to the provider for a shorter summary.
If the provider call fails, the engine keeps the last 6 messages.
The `compact` module of `stynx-agent` also has a 4-stage pipeline (Auto → Micro → Session Memory → Full). The engine does not use it yet.

### Retries

When the provider is busy or returns a server error, the engine tries again, up to 8 times.
The wait starts at 1 second and doubles each time, up to 60 seconds, with jitter. A toast shows `retry n/8`.

## Architecture

The project is a Rust workspace with 7 crates. Each crate is a folder at the repository root, and each folder has its own README.
Most modules use `domain/`, `application/`, and `infrastructure/` layers, where the layers help.

| Folder | Crate | Contents |
|---|---|---|
| [`core/`](core/README.md) | `stynx-core` | The shared types and traits for messages, providers, tools, and permissions. The error types (`errors`), and the settings, hooks, and intern config (`config`). |
| [`providers/`](providers/README.md) | `stynx-providers` | The Anthropic provider with SSE streams, the OpenAI-compatible provider, and the credentials (`auth`). |
| [`tools/`](tools/README.md) | `stynx-tools` | 39 tools, such as file I/O, shell, web, tasks, schedules, and LSP, and the MCP tool wrapper. |
| [`agent/`](agent/README.md) | `stynx-agent` | The app assembly, the engine with hooks and the undo stack (`engine`), compaction (`compact`), permissions (`permission`), session files (`sessions`), slash commands (`commands`), and truncus (`truncus`). |
| [`remote/`](remote/README.md) | `stynx-remote` | The SSH hosts, the status of each machine, the install of stynx over SSH, and the `stynx serve` daemon for agents, terminals, files, and git on other machines. |
| [`cli/`](cli/README.md) | `stynx-code` | The `stynx` binary: flags, the main loop, skills, and the ratatui terminal UI (`tui`). |
| [`desktop/`](desktop/README.md) | `stynx-desktop` | The GPUI desktop app: Chat mode and Code mode, files, terminals, git, language servers, and MCP. |

The dependency order is `core` → `providers`, `tools` → `agent` → `cli`, `desktop`. The `remote` crate uses `core` and `agent`, and `cli` and `desktop` use `remote`.

## License

stynx-code is under the MIT license. See [`LICENSE`](LICENSE).
