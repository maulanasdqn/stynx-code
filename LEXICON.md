# Lexicon

This file is the project dictionary for STE and STE-C (rule C9.1).
Each word in it has one meaning in the whole project.
The STE checker reads the tables in this file.

Add a row when you use a new domain word.
A word in the "Technical nouns" table or the "Technical verbs" table overrides the words-to-avoid list of the standard.

## Technical nouns

| Word | Meaning |
|---|---|
| `agent` | The main model loop that reads a request, calls tools, and writes the reply. |
| `intern` | A cheaper model that the agent gives a task to. Each intern has a provider, a model, and an API key. |
| `provider` | The service that runs a model, such as Claude or DeepSeek. |
| `model` | One language model of a provider, such as `claude-opus-4-8`. |
| `engine` | The query loop that sends a conversation to a provider and runs the tool calls. |
| `conversation` | The list of messages that the engine sends to the provider. |
| `session` | One saved conversation in a workspace, with an ID and a title. |
| `turn` | One request and the full reply of the agent, with its tool calls. |
| `transcript` | The list of rows that the UI shows for a session. |
| `tool` | A function that the agent can call, such as `bash` or `file_edit`. |
| `workspace` | The project folder that the agent works in. |
| `permission` | The decision to allow or deny a tool call. |
| `mode` | The permission mode: normal, auto-accept, plan, or bypass. |
| `hook` | A shell command that runs at a fixed point, such as `pre-tool-use`. |
| `skill` | A folder with a `SKILL.md` file that gives the agent instructions for one task. |
| `compaction` | The summary that replaces old messages when the conversation is too long. |
| `thinking` | The reasoning text that a model writes before its reply. |
| `mention` | A file path in a prompt that starts with `@`. |
| `reference` | A document that the user attaches. The agent reads it as context. |
| `queue` | The messages that wait until the current turn ends. |
| `lesson` | A short fact from truncus about a past session, such as a fix or a pitfall. |
| `truncus` | The memory service that stores summaries of past sessions. |
| `fingerprint` | A SHA-256 hash of file bytes. A save fails when the file on disk has a different fingerprint. |
| `diff` | The added and removed lines between two versions of a file. |
| `server` | A language server that the IDE starts for a file type. |
| `terminal` | A shell in a PTY. The IDE shows local terminals in a panel. The daemon of a machine keeps its remote terminals. |
| `terminal output` | The last 1 MiB of output of a remote terminal. The daemon sends it again to each client that watches the terminal. |
| `workspace files` | The files and git state of the workspace that Code mode shows. They are on This computer or on another machine. |
| `remote workspace` | A workspace folder on another machine, with the link to the daemon of that machine. |
| `file update` | The new text of a file, with the fingerprint of the version that the client loaded. |
| `machine terminal` | The terminal panel of the selected machine. It shows local shells for This computer and remote shells for another machine. |
| `sink` | The two callbacks that get the output and the exit of a remote terminal in a client. |
| `notice` | A request that gets no reply, such as terminal input or a resize. |
| `panel` | One area of the desktop window, such as the sidebar or the agent panel. |
| `catalog` | The fixed list of known providers, with the base URL, the key variable, and the models of each one. |
| `dialect` | The request details that differ between OpenAI-compatible providers, such as the auth header and the token limit field. |
| `endpoint` | The base URL, the API key, and the model that stynx uses for one provider. |
| `key source` | The place that an API key comes from: `keys.json`, the environment, or a Claude login. |
| `monogram` | The colored tile with 1 or 2 letters that the desktop app shows for a provider. |
| `mark` | The Stynx logo. The desktop app shows the same image as the favicon of stynx.app. |
| `machine` | A computer that can run stynx: this computer, or an SSH host. |
| `host` | An entry of `~/.ssh/config`, by its alias. |
| `platform` | The operating system and the CPU architecture of a machine, from `uname -sm`. |
| `target` | The Rust target triple of a build, such as `aarch64-unknown-linux-musl`. |
| `chip` | A small rounded button that the desktop app shows for one choice, such as a model. |
| `daemon` | The `stynx serve` process. It keeps the agents of a machine when no app is connected. |
| `agent host` | The child process of the daemon that runs one agent in its workspace folder. |
| `frame` | One JSON line of the daemon protocol. |
| `link` | The connection of the app to the daemon of one machine. |
| `agent request` | A permission prompt or a question that an agent sends, with the id of the agent and the id of the request. |
| `draft` | A conversation on another machine that has no agent yet. The first message starts the agent. |
| `workspace list` | The folders that the daemon of a machine keeps in `~/.stynx/workspaces.json`. |
| `workspace summary` | The path of a workspace with its git branch. The daemon sends the workspace list as workspace summaries. |
| `branch` | The current git branch of a workspace, from its `HEAD` file. A detached `HEAD` gives the short commit. |
| `retry` | A timer that connects a stopped link again. The delay increases from 5 to 60 seconds. |
| `stash` | The local conversation that the app keeps while it shows an agent of another machine. |
| `backlog` | The local events that arrive while the app shows an agent of another machine. The app applies them when you go back. |

## Technical verbs

| Word | Meaning |
|---|---|
| `answer` | Send the choice of the user for a permission request or a question of an agent. |
| `watch` | Get the history of an agent or the output of a remote terminal, then each new event or new output. For workspace files, get the path of each changed file. |
| `forward` | Send a frame from one channel to the next, with no change. |
| `bind` | Attach a listener to a socket path. |
| `record` | Add an event to the history of an agent. |
| `compact` | Replace old messages with a summary to make the conversation shorter. |
| `delegate` | Give a task to an intern. |
| `dispatch` | Send a message to the engine and start a turn. |
| `replay` | Build the transcript rows from a saved conversation. |
| `recall` | Read past summaries and lessons from truncus. |
| `capture` | Send a finished conversation to truncus. |
| `expand` | Replace a slash command or a file mention with its full text. |
| `stage` | Add a change to the git index. |
| `unstage` | Remove a change from the git index. |
| `drain` | Send the next queued message when a turn ends. |
| `stream` | Show a reply in parts while the provider sends it. |
| `sanitize` | Remove unsafe or unwanted parts from text before it goes to a provider. |
| `reveal` | Open a file and move the cursor to a line. |
| `refresh` | Load a view or a cached value again from its source. |
| `focus` | Give the keyboard focus to a UI element. |
| `toggle` | Set a boolean state to its opposite value. |
| `spawn` | Start a child process or an async task. |
| `respond` | Give the answer to a pending request, such as a permission prompt. |
| `search` | Find all text matches in files, a registry, or a memory store. |
| `ask` | Show a question to the user and wait for the answer. |
| `summarize` | Write a short summary of a longer text or a list of events. |
| `walk` | Visit each node of a tree in order. |
| `truncate` | Cut text or a list to a maximum length. |
| `sync` | Make one copy of a state equal to another copy, such as a document and its language server. |
| `select` | Make one option the current choice. |
| `scroll` | Move the visible part of a view. |
| `attach` | Add a file or an image to a message. |
| `unwatch` | Stop the stream of a terminal or of file changes to one client. The terminal continues to run. |
| `park` | Keep the open tabs of a workspace in memory while the IDE shows another workspace. The tabs come back when the workspace shows again. |
| `pick` | Let the user choose files or a folder in a dialog. |
| `confirm` | Ask the user to approve an action before it runs. |
| `paste` | Put the clipboard contents into an input. |
| `restore` | Put back a saved state, such as a session. |
| `estimate` | Compute an approximate value, such as a token count. |
| `discard` | Remove uncommitted git changes from the working tree. |
| `commit` | Record the staged git changes as a new commit. |
| `resize` | Change the size of a terminal, a view, or a buffer. |
| `quote` | Put selected lines into the composer as a quoted block. |
| `activate` | Make a tab or an item the active one. |
| `restart` | Stop a process or a server and start it again. |
| `paint` | Draw shapes and text in a custom UI element. |
| `report` | Write the result of a task for the caller. |
| `translate` | Convert a message from one provider format to another. |
| `flush` | Write all buffered output now. |
| `debounce` | Delay an action until the input stops for a time. |
| `inject` | Insert extra context text into a prompt. |
| `submit` | Send the text of an input, such as the composer. |
| `flatten` | Convert a nested list into a flat list. |
| `collapse` | Close all open folders of a tree. |
| `blend` | Mix two colors into one color. |
| `shape` | Lay out text into glyphs for drawing. |
| `detect` | Find a property of the environment, such as the shell or the language. |
| `ingest` | Add documents to a knowledge base. |
| `capitalize` | Make the first letter of a word upper case. |
| `judge` | Score the answer of a benchmark task with a model. |
| `probe` | Test whether a tool or a server is available. |
| `extract` | Take one part out of a larger text or structure. |
| `notify` | Send a message that needs no reply, such as an LSP notification. |
| `finish` | Mark a running operation as complete and record its result. |

## Approved abbreviations

| Word | Meaning |
|---|---|
| `mcp` | Model Context Protocol. |
| `lsp` | Language Server Protocol. |
| `pty` | Pseudo-terminal. |
| `tui` | Terminal user interface. |
| `ide` | Integrated development environment: the Code mode of the desktop app. |
| `api` | Application programming interface. |
| `uri` | Uniform resource identifier. |
| `env` | Environment, as in an environment variable. |
| `npm` | The Node package manager. |
| `spec` | Specification: the catalog entry of one provider. |

## Words to avoid

| Word | Use instead |
|---|---|

## Examples of rows

- Technical noun: `invoice` is a request for payment that the billing service sends to a customer.
- Technical verb: `reconcile` means to match a ledger entry with a bank transaction.
- Approved abbreviation: `sku` is a stock keeping unit.
- Word to avoid: `client`. Use `customer` for a person who pays, and `apiClient` for code.
