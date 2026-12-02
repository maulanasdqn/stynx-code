use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::RemoteError;
use crate::platform::Platform;
use crate::status::STYNX_VERSION;

pub const BINARY_DIR_ENV: &str = "STYNX_REMOTE_BINARY_DIR";
const RELEASE_URL: &str = "https://github.com/maulanasdqn/stynx-code/releases/download";
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);
const BINARY_NAME: &str = "stynx";

pub async fn fetch_stynx_binary(platform: Platform) -> Result<PathBuf, RemoteError> {
    let target = platform.target_triple();
    if let Some(path) = find_override_binary(target) {
        return Ok(path);
    }
    let cache_dir = resolve_cache_dir(target)?;
    let cached = cache_dir.join(BINARY_NAME);
    if cached.is_file() {
        return Ok(cached);
    }
    download_binary(target, &cache_dir).await?;
    Ok(cached)
}

fn find_override_binary(target: &str) -> Option<PathBuf> {
    let dir = std::env::var_os(BINARY_DIR_ENV)?;
    let path = PathBuf::from(dir).join(target).join(BINARY_NAME);
    path.is_file().then_some(path)
}

fn resolve_cache_dir(target: &str) -> Result<PathBuf, RemoteError> {
    let home = stynx_core::config::resolve_home_dir().ok_or(RemoteError::MissingHome)?;
    Ok(home.join(".stynx").join("remote").join(STYNX_VERSION).join(target))
}

fn build_release_url(target: &str) -> String {
    format!("{RELEASE_URL}/desktop-v{STYNX_VERSION}/stynx-{target}.tar.gz")
}

async fn download_binary(target: &str, cache_dir: &Path) -> Result<(), RemoteError> {
    let url = build_release_url(target);
    let archive = fetch_archive(&url).await.map_err(|reason| RemoteError::MissingBinary {
        target: target.to_string(),
        url: url.clone(),
        reason,
        env: BINARY_DIR_ENV,
    })?;
    let archive_path = save_archive(cache_dir, &archive).await?;
    extract_archive(&archive_path, cache_dir).await?;
    tokio::fs::remove_file(&archive_path).await.ok();
    log_download(target);
    Ok(())
}

fn log_download(target: &str) {
    tracing::info!("Downloaded the stynx build for {target}.");
}

async fn save_archive(cache_dir: &Path, archive: &[u8]) -> Result<PathBuf, RemoteError> {
    tokio::fs::create_dir_all(cache_dir).await.map_err(|source| RemoteError::from_io(cache_dir, source))?;
    let archive_path = cache_dir.join("stynx.tar.gz");
    tokio::fs::write(&archive_path, archive).await.map_err(|source| RemoteError::from_io(&archive_path, source))?;
    Ok(archive_path)
}

async fn fetch_archive(url: &str) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder().timeout(DOWNLOAD_TIMEOUT).build().map_err(|err| err.to_string())?;
    let response = client.get(url).send().await.map_err(|err| err.to_string())?;
    if !response.status().is_success() {
        return Err(format!("the server returned {}", response.status()));
    }
    let bytes = response.bytes().await.map_err(|err| err.to_string())?;
    Ok(bytes.to_vec())
}

async fn extract_archive(archive_path: &Path, cache_dir: &Path) -> Result<(), RemoteError> {
    let status = tokio::process::Command::new("tar")
        .arg("-xzf")
        .arg(archive_path)
        .arg("-C")
        .arg(cache_dir)
        .status()
        .await
        .map_err(|source| RemoteError::from_io(archive_path, source))?;
    let binary = cache_dir.join(BINARY_NAME);
    if status.success() && binary.is_file() {
        return Ok(());
    }
    let reason = std::io::Error::other(format!("tar exited with {status} and gave no {BINARY_NAME} file"));
    Err(RemoteError::from_io(archive_path, reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_release_url_names_the_version_and_target() {
        let url = build_release_url("aarch64-unknown-linux-musl");
        assert!(url.ends_with(&format!("/desktop-v{STYNX_VERSION}/stynx-aarch64-unknown-linux-musl.tar.gz")));
    }
}
