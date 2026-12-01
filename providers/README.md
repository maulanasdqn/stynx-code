# stynx-providers

`stynx-providers` connects stynx to the model providers and finds the credentials.
It depends on `stynx-core`.

## Providers

| Type | Service |
|---|---|
| `AnthropicProvider` | The Claude Messages API, with SSE streams. It uses an OAuth token or an API key. It also reads the plan limits: `Utilization`, `RateLimit`, and `ExtraUsage`. |
| `OpenAiProvider` | Each OpenAI-compatible chat API, such as DeepSeek, OpenRouter, OpenAI, Qwen, MiMo, or a local Ollama server. It translates the messages and the tool schemas to the OpenAI format. |

Both types implement the `Provider` trait of `stynx-core`.
A request that fails with a transient error gets up to 4 attempts.
The wait time starts at 300 ms and doubles after each attempt.

## Modules

| Module | Contents |
|---|---|
| crate root (`infrastructure`) | The 2 providers, the SSE parser, the Anthropic request builder, and the HTTP retry. |
| `auth` | The function `resolve_credential` and the type `Credential`. The credential sources: the macOS Keychain, the credential files, and the OAuth PKCE login with a local callback server, token refresh, and a token store. |

## Use

```rust
use stynx_providers::{AnthropicProvider, OpenAiProvider};
use stynx_providers::auth::resolve_credential;
```

## Test

```sh
cargo test -p stynx-providers
```
