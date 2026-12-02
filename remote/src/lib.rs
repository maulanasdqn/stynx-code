mod binary;
mod error;
mod install;
mod platform;
mod ssh;
mod ssh_config;
mod status;

pub use binary::{BINARY_DIR_ENV, fetch_stynx_binary};
pub use error::RemoteError;
pub use install::{InstallReport, install_stynx};
pub use platform::{Architecture, OperatingSystem, Platform};
pub use ssh::{Upload, quote_shell, run_remote_script, upload_file};
pub use ssh_config::{SshHost, list_ssh_hosts};
pub use status::{MachineStatus, REMOTE_BINARY_PATH, STYNX_VERSION, fetch_machine_status};
