# stynx-remote

`stynx-remote` installs stynx on other machines over SSH. It also reads the status of each machine.
It uses the system `ssh` command. So it uses the hosts in `~/.ssh/config`, your SSH keys, and your SSH agent.
It depends on `stynx-core` only. The CLI and the desktop app depend on it.

## Modules

| Module | Contents |
|---|---|
| `ssh_config` | `list_ssh_hosts` reads the hosts of `~/.ssh/config` and its `Include` files. It skips patterns such as `Host *`. |
| `ssh` | `run_remote_script` and `upload_file` run a POSIX `sh` script on a host with `BatchMode`, so `ssh` never asks for a password. |
| `platform` | `Platform` maps the output of `uname -sm` to a Rust target, such as `aarch64-unknown-linux-musl`. |
| `status` | `fetch_machine_status` reads the platform and the installed stynx version of a host. |
| `binary` | `fetch_stynx_binary` finds the stynx build for a target. It reads `STYNX_REMOTE_BINARY_DIR` first, then the cache in `~/.stynx/remote`, then the GitHub release. |
| `install` | `install_stynx` uploads the build to `~/.stynx/bin/stynx` on the host. It runs the new binary before it replaces the old one. |

## Builds

The Linux builds use musl and static links. So they run on each Linux distribution, NixOS and SteamOS too.
To make the Linux builds on macOS, use `cargo-zigbuild`:

```sh
rustup target add aarch64-unknown-linux-musl x86_64-unknown-linux-musl
cargo zigbuild --release -p stynx-code --target aarch64-unknown-linux-musl
cargo zigbuild --release -p stynx-code --target x86_64-unknown-linux-musl
```

The `Desktop release` workflow attaches `stynx-<target>.tar.gz` to each `desktop-v*` release.
