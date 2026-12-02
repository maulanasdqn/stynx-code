use crate::error::RemoteError;
use crate::platform::Platform;
use crate::ssh::run_remote_script;

pub const REMOTE_BINARY_PATH: &str = "$HOME/.stynx/bin/stynx";
pub const STYNX_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineStatus {
    pub platform: Platform,
    pub version: Option<String>,
}

impl MachineStatus {
    pub fn is_current(&self) -> bool {
        self.version.as_deref() == Some(STYNX_VERSION)
    }
}

pub async fn fetch_machine_status(host: &str) -> Result<MachineStatus, RemoteError> {
    let script = format!("uname -sm; \"{REMOTE_BINARY_PATH}\" --version 2>/dev/null || true");
    let output = run_remote_script(host, &script).await?;
    parse_status_output(host, &output)
}

fn parse_status_output(host: &str, output: &str) -> Result<MachineStatus, RemoteError> {
    let mut lines = output.lines().filter(|line| !line.trim().is_empty());
    let uname = lines.next().unwrap_or_default();
    let platform = Platform::parse_uname(uname)
        .ok_or_else(|| RemoteError::UnsupportedPlatform { host: host.to_string(), platform: uname.trim().to_string() })?;
    let version = lines.next().and_then(parse_version);
    Ok(MachineStatus { platform, version })
}

pub(crate) fn parse_version(line: &str) -> Option<String> {
    let word = line.split_whitespace().last()?;
    word.starts_with(|character: char| character.is_ascii_digit()).then(|| word.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_output_gives_platform_and_version() {
        let status = parse_status_output("raspi", "Linux aarch64\nstynx 0.34.0\n").expect("the output parses");
        assert_eq!(status.platform.target_triple(), "aarch64-unknown-linux-musl");
        assert_eq!(status.version.as_deref(), Some("0.34.0"));
        let missing = parse_status_output("legion", "Linux x86_64\n").expect("the output parses");
        assert_eq!(missing.version, None);
        assert!(parse_status_output("toaster", "Plan9 mips\n").is_err());
    }
}
