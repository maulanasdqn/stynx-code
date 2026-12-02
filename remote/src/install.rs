use crate::binary::fetch_stynx_binary;
use crate::error::RemoteError;
use crate::platform::Platform;
use crate::ssh::{Upload, upload_file};
use crate::status::{fetch_machine_status, parse_version};

const INSTALL_SCRIPT: &str = r#"set -e
dir="$HOME/.stynx/bin"
mkdir -p "$dir"
cat > "$dir/stynx.new"
chmod 755 "$dir/stynx.new"
"$dir/stynx.new" --version
mv -f "$dir/stynx.new" "$dir/stynx""#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallReport {
    pub platform: Platform,
    pub version: String,
}

pub async fn install_stynx(host: &str) -> Result<InstallReport, RemoteError> {
    let status = fetch_machine_status(host).await?;
    let binary_path = fetch_stynx_binary(status.platform).await?;
    let bytes = tokio::fs::read(&binary_path).await.map_err(|source| RemoteError::from_io(&binary_path, source))?;
    let output = upload_file(Upload { host, script: INSTALL_SCRIPT, bytes: &bytes }).await?;
    let version = find_installed_version(host, &output)?;
    log_install(host, &version);
    Ok(InstallReport { platform: status.platform, version })
}

fn log_install(host: &str, version: &str) {
    tracing::info!("Installed stynx {version} on {host}.");
}

fn find_installed_version(host: &str, output: &str) -> Result<String, RemoteError> {
    output.lines().rev().find_map(parse_version).ok_or_else(|| RemoteError::BrokenInstall {
        host: host.to_string(),
        output: output.trim().to_string(),
    })
}
