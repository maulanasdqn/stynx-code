# stynx-remote

`stynx-remote` installs stynx on other machines over SSH. It also reads the status of each machine and runs agents and terminals on it.
It uses the system `ssh` command. So it uses the hosts in `~/.ssh/config`, your SSH keys, and your SSH agent.
It depends on `stynx-core` and `stynx-agent`. The CLI and the desktop app depend on it.

## Modules

| Module | Contents |
|---|---|
| `ssh_config` | `list_ssh_hosts` reads the hosts of `~/.ssh/config` and its `Include` files. It skips patterns such as `Host *`. |
| `ssh` | `run_remote_script` and `upload_file` run a POSIX `sh` script on a host with `BatchMode`, so `ssh` never asks for a password. |
| `platform` | `Platform` maps the output of `uname -sm` to a Rust target, such as `aarch64-unknown-linux-musl`. |
| `status` | `fetch_machine_status` reads the platform and the installed stynx version of a host. |
| `binary` | `fetch_stynx_binary` finds the stynx build for a target. It reads `STYNX_REMOTE_BINARY_DIR` first, then the cache in `~/.stynx/remote`, then the GitHub release. |
| `install` | `install_stynx` uploads the build to `~/.stynx/bin/stynx` on the host. It runs the new binary before it replaces the old one. |
| `protocol` | The frames between a client and the daemon, as JSON lines. A client sends a `RequestFrame`. The daemon sends a `ServerFrame`. |
| `serve` | `run_daemon` keeps the agents, the terminals, and the workspace list of a machine, and listens on `~/.stynx/serve.sock`. `run_stdio_proxy` connects stdin and stdout to the socket, and starts the daemon if it does not run. |
| `terminal` | `TerminalRegistry` runs shells in PTYs. The daemon and the local terminal panel of the desktop app both use it. |
| `agent_host` | `run_agent_host` runs one agent in one folder. The daemon starts it as a child process, `stynx serve --agent`. |
| `client` | `connect_machine` opens a `MachineLink` to a daemon over SSH. The link starts agents, sends prompts, answers permission prompts, and opens terminals. |

## Agents on a machine

1. The client runs `ssh <host> stynx serve --stdio`.
2. The proxy connects to the daemon. If the daemon does not run, the proxy starts it in the background. On Linux, the proxy uses `systemd-run --user --scope` when the proxy runs in a login session. So logind does not stop the daemon when the SSH session stops.
3. The client sends `hello`. If the daemon has a different version or protocol number, the client stops it and connects again.
4. The daemon starts each agent as a child process with the folder as its working directory. So the tools of each agent use the correct folder.
5. Each agent event gets a sequence number. `watch_agent` returns the history and the last sequence number. The daemon then sends only the newer events.

The daemon sends `agents_changed` to each client when the state of an agent changes. It sends `workspaces_changed` when the workspace list changes.
The workspace list is in `~/.stynx/workspaces.json`. When an agent starts in a folder, the daemon adds the folder to the list. An agent waits for you when it asks for permission or asks a question.

## Terminals on a machine

1. `open_terminal` starts a shell in a PTY in the folder. The daemon keeps the terminal when the client disconnects.
2. The daemon keeps the last 1 MiB of the output of each terminal.
3. `watch_terminal` sends that output, then each new output, as `terminal_output` frames. The bytes are in base64.
4. The daemon sends the next frame only after it wrote the last frame. So a fast command, such as `yes`, cannot fill the memory of the daemon.
5. `write_terminal`, `resize_terminal`, and `unwatch_terminal` are notices. The daemon sends no reply, so input does not wait for a round trip.

The daemon sends `terminals_changed` when a terminal opens or closes, and `terminal_exited` to each client that watches a terminal that stopped.

## Builds

The Linux builds use musl and static links. So they run on each Linux distribution, NixOS and SteamOS too.
To make the Linux builds on macOS, use `cargo-zigbuild`:

```sh
rustup target add aarch64-unknown-linux-musl x86_64-unknown-linux-musl
cargo zigbuild --release -p stynx-code --target aarch64-unknown-linux-musl
cargo zigbuild --release -p stynx-code --target x86_64-unknown-linux-musl
```

The `Desktop release` workflow attaches `stynx-<target>.tar.gz` to each `desktop-v*` release.
