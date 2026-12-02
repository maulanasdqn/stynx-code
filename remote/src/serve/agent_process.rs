use std::path::Path;
use std::process::Stdio;

use tokio::io::BufReader;
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::mpsc;

use crate::error::RemoteError;
use crate::protocol::{AgentCommand, HostOutput, read_frame, write_frame};

pub(super) struct AgentProcess {
    pub commands: mpsc::UnboundedSender<AgentCommand>,
    pub outputs: mpsc::UnboundedReceiver<HostOutput>,
}

pub(super) fn spawn_agent_process(workspace: &Path, provider: Option<&str>) -> Result<AgentProcess, RemoteError> {
    let binary = std::env::current_exe().map_err(|source| RemoteError::from_io(Path::new("stynx"), source))?;
    let mut command = Command::new(&binary);
    command.args(["serve", "--agent", "--workspace"]).arg(workspace);
    if let Some(provider) = provider {
        command.arg("--provider").arg(provider);
    }
    let mut child = command
        .current_dir(workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|source| RemoteError::from_io(&binary, source))?;
    let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let reason = std::io::Error::other("the agent process has no stdin or stdout");
        return Err(RemoteError::from_io(&binary, reason));
    };
    let (commands, command_receiver) = mpsc::unbounded_channel();
    let (output_sender, outputs) = mpsc::unbounded_channel();
    tokio::spawn(write_commands(stdin, command_receiver));
    tokio::spawn(read_outputs(child, stdout, output_sender));
    Ok(AgentProcess { commands, outputs })
}

async fn write_commands(mut stdin: ChildStdin, mut commands: mpsc::UnboundedReceiver<AgentCommand>) {
    while let Some(command) = commands.recv().await {
        if write_frame(&mut stdin, &command).await.is_err() {
            break;
        }
    }
}

async fn read_outputs(mut child: Child, stdout: ChildStdout, outputs: mpsc::UnboundedSender<HostOutput>) {
    let mut reader = BufReader::new(stdout);
    while let Ok(Some(output)) = read_frame::<HostOutput>(&mut reader).await {
        if outputs.send(output).is_err() {
            break;
        }
    }
    if let Ok(status) = child.wait().await
        && !status.success()
    {
        let message = format!("The agent process stopped with {status}.");
        let _ = outputs.send(HostOutput::Failed { message });
    }
}
