# Third-party notices

## Koma

Portions of the Stynx desktop IDE (Code mode) are derived from **Koma**,
https://github.com/aula-id/koma, Copyright the Koma authors (aula-id),
licensed under the Apache License, Version 2.0. The full license text is in
[`licenses/koma-APACHE-2.0.txt`](licenses/koma-APACHE-2.0.txt).

These files were modified by Stynx: they were translated from Koma's Rust host
(and earlier its TypeScript/React UI), renamed, restructured, and adapted to
the Stynx GPUI app.

| Stynx file | Derived from (Koma) |
|---|---|
| `src/application/workspace/root.rs` | `src-agent/src/app/runtime/client/file_ops.rs` (`resolve_contained`, `safe_join`, `partial_canonicalize`) |
| `src/application/workspace/fs_ops.rs` | `src-agent/src/app/runtime/client/file_ops.rs` (read/save with fingerprints, binary sniff) |
| `src/application/terminal/shells.rs` | `src-agent/src/app/runtime/client/terminal_host.rs` (`shell_args`, shell discovery, macOS zsh key bindings) |
| `src/application/terminal/manager.rs` | `src-agent/src/app/runtime/client/terminal_host.rs` (PTY sessions, reader loop, resize, kill) |
| `src/application/git/status.rs` | `src-agent/src/app/runtime/client/git.rs` (`compute_git_status` porcelain v2 parser) |
| `src/application/git/diff.rs` | `src-agent/src/app/runtime/client/git.rs` (`compute_git_diff`) |
| `src/application/git/ops.rs` | `src-agent/src/app/runtime/client/git.rs` (`git_stage`, `git_unstage`, `git_discard`, `git_commit`) |
| `src/application/git/cli.rs` | `src-agent/src/app/runtime/client/git.rs` (`git_cmd`, `git_failure`) |
| `src/application/lsp/framing.rs` | `src-agent/src/lsp/client.rs` (Content-Length framing) |
| `src/application/lsp/server.rs` | `src-agent/src/lsp/client.rs` (spawn, initialize handshake, request/notification routing) |
| `src/application/lsp/catalog.rs` | `src-agent/src/lsp/catalog.rs` (language server catalog) |

Licensed under the Apache License, Version 2.0 (the "License"); you may not use
these files except in compliance with the License. Unless required by
applicable law or agreed to in writing, software distributed under the License
is distributed on an "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
KIND, either express or implied.
