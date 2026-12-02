#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StynxBuild {
    pub version: String,
    pub protocol: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    #[error("cannot find the home folder. Set HOME, then try again")]
    MissingHome,
    #[error("could not start ssh ({source}). Install OpenSSH, then try again")]
    SpawnSsh { source: std::io::Error },
    #[error("{host} did not answer in {seconds} seconds. Make sure that the machine is on and on the network")]
    Timeout { host: String, seconds: u64 },
    #[error("ssh {host} failed: {reason}")]
    SshFailed { host: String, reason: String },
    #[error("{host} runs \"{platform}\". stynx has no build for this platform")]
    UnsupportedPlatform { host: String, platform: String },
    #[error("could not download the stynx build for {target} from {url} ({reason}). Put a build in {env}/{target}/stynx, then try again")]
    MissingBinary { target: String, url: String, reason: String, env: &'static str },
    #[error("could not use {path} ({source})")]
    Io { path: String, source: std::io::Error },
    #[error("the new stynx on {host} did not print its version. Output: {output}")]
    BrokenInstall { host: String, output: String },
    #[error("could not start the stynx daemon at {path}. Read ~/.stynx/serve.log on that machine")]
    DaemonUnavailable { path: String },
    #[error("the connection to {host} closed ({reason}). Make sure that stynx is installed there, then try again")]
    Disconnected { host: String, reason: String },
    #[error("{host}: {message}")]
    Daemon { host: String, message: String },
    #[error("{host} runs stynx {} with protocol {}, and this app needs stynx {} with protocol {}. Update stynx on {host}, then try again", found.version, found.protocol, expected.version, expected.protocol)]
    OutdatedStynx { host: String, found: StynxBuild, expected: StynxBuild },
    #[error("{host} sent a reply that this app does not know. Update stynx on both machines")]
    UnexpectedReply { host: String },
}

impl RemoteError {
    pub(crate) fn from_io(path: &std::path::Path, source: std::io::Error) -> Self {
        Self::Io { path: path.display().to_string(), source }
    }
}
