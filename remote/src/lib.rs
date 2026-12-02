mod agent_host;
mod binary;
mod client;
mod error;
pub mod git;
mod install;
mod platform;
mod protocol;
#[cfg(unix)]
mod serve;
mod ssh;
mod ssh_config;
mod status;
pub mod terminal;
pub mod workspace;

pub use agent_host::{HostOptions, run_agent_host};
pub use binary::{BINARY_DIR_ENV, fetch_stynx_binary};
pub use client::{
    MachineEvent, MachineEvents, MachineLink, MachineTarget, RemoteWorkspace, TerminalSink, connect_machine,
};
pub use error::{RemoteError, StynxBuild};
pub use install::{InstallReport, install_stynx};
pub use platform::{Architecture, OperatingSystem, Platform};
pub use protocol::{
    AgentRequest, AgentState, AgentSummary, MachineHello, PermissionAnswer, TerminalSummary, WorkspaceSummary,
};
#[cfg(unix)]
pub use serve::{run_daemon, run_stdio_proxy};
pub use ssh::{Upload, quote_shell, run_remote_script, upload_file};
pub use ssh_config::{SshHost, list_ssh_hosts};
pub use status::{MachineStatus, REMOTE_BINARY_PATH, STYNX_VERSION, fetch_machine_status};
