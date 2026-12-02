pub struct ServeOptions {
    pub is_stdio: bool,
    pub is_agent: bool,
    pub workspace: Option<String>,
    pub provider: Option<String>,
}

pub async fn run_serve_command(options: ServeOptions) -> bool {
    if options.is_agent {
        let workspace = options.workspace.unwrap_or_else(read_current_dir);
        stynx_remote::run_agent_host(stynx_remote::HostOptions { workspace, provider: options.provider }).await;
        return true;
    }
    run_daemon_mode(options.is_stdio).await
}

fn read_current_dir() -> String {
    std::env::current_dir().map(|path| path.display().to_string()).unwrap_or_else(|_| ".".into())
}

#[cfg(unix)]
async fn run_daemon_mode(is_stdio: bool) -> bool {
    let result = if is_stdio { stynx_remote::run_stdio_proxy().await } else { stynx_remote::run_daemon().await };
    match result {
        Ok(()) => true,
        Err(err) => {
            eprintln!("stynx serve failed. {err}");
            false
        }
    }
}

#[cfg(not(unix))]
async fn run_daemon_mode(_is_stdio: bool) -> bool {
    eprintln!("stynx serve works on macOS and Linux only. Use a macOS or Linux machine as the host.");
    false
}
