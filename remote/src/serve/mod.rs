mod agent_process;
mod connection;
mod folders;
mod history;
mod registry;
mod workspaces;

use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::AsyncWriteExt as _;
use tokio::net::{UnixListener, UnixStream};

use crate::error::RemoteError;
use registry::AgentRegistry;

const SOCKET_NAME: &str = "serve.sock";
const LOG_NAME: &str = "serve.log";
const SOCKET_MODE: u32 = 0o600;
const START_ATTEMPTS: u32 = 50;
const START_INTERVAL: Duration = Duration::from_millis(100);

fn resolve_stynx_path(name: &str) -> Result<PathBuf, RemoteError> {
    let home = stynx_core::config::resolve_home_dir().ok_or(RemoteError::MissingHome)?;
    Ok(home.join(".stynx").join(name))
}

pub async fn run_daemon() -> Result<(), RemoteError> {
    let path = resolve_stynx_path(SOCKET_NAME)?;
    if UnixStream::connect(&path).await.is_ok() {
        log_daemon_event("Found a running stynx daemon", &path);
        return Ok(());
    }
    let listener = bind_socket(&path)?;
    let stynx_dir = path.parent().map(Path::to_path_buf);
    let registry = Arc::new(AgentRegistry::new(stynx_dir));
    log_daemon_event("Started the stynx daemon", &path);
    let acceptor = tokio::spawn(accept_connections(listener, Arc::clone(&registry)));
    registry.shutdown.notified().await;
    acceptor.abort();
    registry.close_all();
    let _ = std::fs::remove_file(&path);
    log_daemon_event("Stopped the stynx daemon", &path);
    Ok(())
}

fn log_daemon_event(event: &str, path: &Path) {
    tracing::info!("{event} at {}.", path.display());
}

async fn accept_connections(listener: UnixListener, registry: Arc<AgentRegistry>) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => drop(tokio::spawn(connection::run_connection(stream, Arc::clone(&registry)))),
            Err(err) => log_accept_failure(&err),
        }
    }
}

fn log_accept_failure(err: &std::io::Error) {
    tracing::warn!("Could not accept a connection: {err}");
}

fn bind_socket(path: &Path) -> Result<UnixListener, RemoteError> {
    let _ = std::fs::remove_file(path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| RemoteError::from_io(parent, source))?;
    }
    let listener = UnixListener::bind(path).map_err(|source| RemoteError::from_io(path, source))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(SOCKET_MODE))
        .map_err(|source| RemoteError::from_io(path, source))?;
    Ok(listener)
}

pub async fn run_stdio_proxy() -> Result<(), RemoteError> {
    let path = resolve_stynx_path(SOCKET_NAME)?;
    let stream = connect_or_start(&path).await?;
    let (mut socket_reader, mut socket_writer) = stream.into_split();
    let mut stdout = tokio::io::stdout();
    let upload = tokio::spawn(async move {
        let _ = tokio::io::copy(&mut tokio::io::stdin(), &mut socket_writer).await;
        let _ = socket_writer.shutdown().await;
    });
    let _ = tokio::io::copy(&mut socket_reader, &mut stdout).await;
    upload.abort();
    Ok(())
}

async fn connect_or_start(path: &Path) -> Result<UnixStream, RemoteError> {
    if let Ok(stream) = UnixStream::connect(path).await {
        return Ok(stream);
    }
    start_daemon_process()?;
    for _ in 0..START_ATTEMPTS {
        tokio::time::sleep(START_INTERVAL).await;
        if let Ok(stream) = UnixStream::connect(path).await {
            return Ok(stream);
        }
    }
    Err(RemoteError::DaemonUnavailable { path: path.display().to_string() })
}

fn start_daemon_process() -> Result<(), RemoteError> {
    let binary = std::env::current_exe().map_err(|source| RemoteError::from_io(Path::new("stynx"), source))?;
    let log_path = resolve_stynx_path(LOG_NAME)?;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|source| RemoteError::from_io(&log_path, source))?;
    std::process::Command::new(&binary)
        .arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .process_group(0)
        .spawn()
        .map_err(|source| RemoteError::from_io(&binary, source))?;
    Ok(())
}
