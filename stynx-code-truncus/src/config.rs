use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub url: String,
    pub token: String,
}

impl Config {
    pub fn load() -> Option<Config> {
        if let (Ok(url), Ok(token)) = (std::env::var("TRUNCUS_URL"), std::env::var("TRUNCUS_TOKEN"))
            && !url.trim().is_empty()
            && !token.trim().is_empty()
        {
            return Some(Config { url, token });
        }
        let raw = std::fs::read_to_string(Self::resolve_path()?).ok()?;
        let config: Config = toml::from_str(&raw).ok()?;
        if config.url.trim().is_empty() || config.token.trim().is_empty() {
            return None;
        }
        Some(config)
    }

    fn resolve_path() -> Option<PathBuf> {
        dirs::config_dir().map(|p| p.join("truncus").join("config.toml"))
    }
}
