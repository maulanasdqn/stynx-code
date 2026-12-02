use stynx_remote::{AgentSummary, MachineStatus, MachineTarget, Platform, RemoteError, STYNX_VERSION, SshHost};

use crate::infrastructure::cli::RemoteAction;

const LOCAL_NAME: &str = "This computer";

pub async fn run_remote_command(action: &RemoteAction) -> bool {
    match action {
        RemoteAction::List => list_machines().await,
        RemoteAction::Agents => list_agents().await,
        RemoteAction::Install { hosts } => install_on_hosts(hosts).await,
    }
}

async fn list_machines() -> bool {
    let hosts = stynx_remote::list_ssh_hosts();
    let width = hosts.iter().map(|host| host.alias.len()).chain([LOCAL_NAME.len()]).max().unwrap_or_default();
    let local = Platform::find_local().map_or("unknown platform", Platform::label);
    println!("{LOCAL_NAME:width$}  {local}, stynx {STYNX_VERSION}");
    let tasks: Vec<_> = hosts
        .iter()
        .map(|host| tokio::spawn(fetch_status(host.alias.clone())))
        .collect();
    for (host, task) in hosts.iter().zip(tasks) {
        let result = task.await.unwrap_or_else(|err| Err(RemoteError::SshFailed { host: host.alias.clone(), reason: err.to_string() }));
        println!("{:width$}  {}", host.alias, format_status(host, &result));
    }
    true
}

async fn fetch_status(alias: String) -> Result<MachineStatus, RemoteError> {
    stynx_remote::fetch_machine_status(&alias).await
}

fn format_status(host: &SshHost, result: &Result<MachineStatus, RemoteError>) -> String {
    match result {
        Ok(MachineStatus { platform, version: Some(version) }) if version == STYNX_VERSION => {
            format!("{}, stynx {version}", platform.label())
        }
        Ok(MachineStatus { platform, version: Some(version) }) => {
            format!("{}, stynx {version}. Run: stynx remote install {}", platform.label(), host.alias)
        }
        Ok(MachineStatus { platform, version: None }) => {
            format!("{}, no stynx. Run: stynx remote install {}", platform.label(), host.alias)
        }
        Err(err) => format!("unreachable ({}): {err}", host.address()),
    }
}

async fn install_on_hosts(hosts: &[String]) -> bool {
    let tasks: Vec<_> = hosts
        .iter()
        .map(|host| {
            let host = host.clone();
            tokio::spawn(async move { stynx_remote::install_stynx(&host).await })
        })
        .collect();
    let mut is_done = true;
    for (host, task) in hosts.iter().zip(tasks) {
        match task.await {
            Ok(Ok(report)) => println!("{host}: installed stynx {} ({})", report.version, report.platform.label()),
            Ok(Err(err)) => {
                is_done = false;
                eprintln!("{host}: the install failed. {err}");
            }
            Err(err) => {
                is_done = false;
                eprintln!("{host}: the install stopped. {err}");
            }
        }
    }
    is_done
}

async fn list_agents() -> bool {
    let hosts = stynx_remote::list_ssh_hosts();
    let tasks: Vec<_> = hosts.iter().map(|host| tokio::spawn(fetch_agents(host.alias.clone()))).collect();
    for (host, task) in hosts.iter().zip(tasks) {
        match task.await {
            Ok(Ok(agents)) if agents.is_empty() => println!("{}: no agents", host.alias),
            Ok(Ok(agents)) => {
                println!("{}: {} agents", host.alias, agents.len());
                agents.iter().for_each(|agent| println!("  {}", format_agent(agent)));
            }
            Ok(Err(err)) => println!("{}: unreachable. {err}", host.alias),
            Err(err) => println!("{}: the check stopped. {err}", host.alias),
        }
    }
    true
}

async fn fetch_agents(alias: String) -> Result<Vec<AgentSummary>, RemoteError> {
    let (link, _events) = stynx_remote::connect_machine(&MachineTarget::Ssh { host: alias }).await?;
    link.list_agents().await
}

fn format_agent(agent: &AgentSummary) -> String {
    let branch = agent.branch.as_deref().map(|branch| format!(" ({branch})")).unwrap_or_default();
    format!("{}  {:?}  {}{branch}  {}", agent.id, agent.state, agent.workspace, agent.title)
}
