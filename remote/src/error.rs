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
}

impl RemoteError {
    pub(crate) fn from_io(path: &std::path::Path, source: std::io::Error) -> Self {
        Self::Io { path: path.display().to_string(), source }
    }
}
