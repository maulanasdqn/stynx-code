use std::io;

use crate::infrastructure::cli::Cli;

pub(crate) fn start_tracing(cli: &Cli) {
    let default_level = if cli.verbose { "debug" } else { "warn" };
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| default_level.into());
    let is_tui = !Cli::is_piped() && cli.prompt.is_none();
    if is_tui {

        let log_dir = stynx_core::config::resolve_home_dir()
            .map(|h| h.join(".stynx").join("logs"))
            .unwrap_or_else(|| std::path::PathBuf::from(".stynx/logs"));
        let _ = std::fs::create_dir_all(&log_dir);
        match std::fs::OpenOptions::new()
            .create(true).append(true).open(log_dir.join("stynx.log"))
        {
            Ok(file) => {
                tracing_subscriber::fmt()
                    .with_env_filter(env_filter)
                    .with_writer(std::sync::Mutex::new(file))
                    .with_ansi(false)
                    .init();
            }
            Err(_) => {

            }
        }
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .with_writer(io::stderr).init();
    }
}

pub(crate) fn build_session_id() -> String {
    let mut bytes = [0u8; 8];
    if getrandom::getrandom(&mut bytes).is_err() {
        "unknown".to_string()
    } else {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
}
