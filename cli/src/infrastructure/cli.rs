use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "stynx",
    about = "stynx-code — interactive AI coding assistant",
    version,
    after_help = "EXAMPLES:\n  \
        stynx                          Interactive TUI\n  \
        stynx -p 'explain this'        One-shot query\n  \
        cat file.rs | stynx            Pipe mode\n  \
        stynx --json -p 'list files'   JSON output mode\n  \
        stynx remote list              Show the stynx version on each SSH host\n  \
        stynx remote install raspi     Install stynx on the SSH host raspi"
)]
pub struct Cli {
    #[arg(short, long, help = "One-shot prompt to send")]
    pub prompt: Option<String>,

    #[arg(short, long, help = "Override model name")]
    pub model: Option<String>,

    #[arg(long, help = "Output JSON instead of plain text")]
    pub json: bool,

    #[arg(long, help = "Maximum agentic turns")]
    pub max_turns: Option<usize>,

    #[arg(long, help = "System prompt override")]
    pub system: Option<String>,

    #[arg(long, help = "Enable verbose logging")]
    pub verbose: bool,

    #[arg(long, help = "Thinking budget tokens (also sets max_tokens, thinking uses max_tokens - 16384)")]
    pub thinking_budget: Option<u32>,

    #[arg(long, help = "Effort level: max, high, medium, low (enables thinking + effort)")]
    pub effort: Option<String>,

    #[arg(long, help = "Main agent provider: a provider id such as claude, openai, gemini, or ollama, or an intern name")]
    pub provider: Option<String>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    #[command(about = "Install and update stynx on other machines over SSH")]
    Remote {
        #[command(subcommand)]
        action: RemoteAction,
    },
    #[command(about = "Run the daemon that keeps the agents of this machine")]
    Serve {
        #[arg(long, help = "Connect stdin and stdout to the daemon. Start the daemon if it does not run")]
        stdio: bool,
        #[arg(long, hide = true)]
        agent: bool,
        #[arg(long, hide = true)]
        workspace: Option<String>,
        #[arg(long = "provider", id = "agent_provider", hide = true)]
        provider: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum RemoteAction {
    #[command(about = "List the hosts in ~/.ssh/config and the stynx version on each")]
    List,
    #[command(about = "List the agents on each host")]
    Agents,
    #[command(about = "Install or update stynx in ~/.stynx/bin on each host")]
    Install {
        #[arg(required = true, help = "Host names from ~/.ssh/config")]
        hosts: Vec<String>,
    },
}

impl Cli {
    pub fn is_piped() -> bool {
        !std::io::IsTerminal::is_terminal(&std::io::stdin())
    }
}
