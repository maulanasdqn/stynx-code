use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use stynx_core::config::ProviderSettings;

const PROVIDERS_KEY: &str = "providers";
const MAIN_PROVIDER_KEY: &str = "main_provider";

#[derive(Debug, thiserror::Error)]
pub enum SettingsFileError {
    #[error("cannot find the home folder. Set HOME, then try again")]
    MissingHome,
    #[error("could not read {path}: {source}")]
    Read { path: String, source: std::io::Error },
    #[error("{path} is not valid JSON ({source}). Fix the file, then try again")]
    Parse { path: String, source: serde_json::Error },
    #[error("{path} does not hold a JSON object. Fix the file, then try again")]
    NotObject { path: String },
    #[error("could not write {path}: {source}")]
    Write { path: String, source: std::io::Error },
}

pub(crate) fn resolve_stynx_file(name: &str) -> Result<PathBuf, SettingsFileError> {
    let home = stynx_core::config::resolve_home_dir().ok_or(SettingsFileError::MissingHome)?;
    Ok(home.join(".stynx").join(name))
}

pub fn save_provider_settings(id: &str, settings: &ProviderSettings) -> Result<(), SettingsFileError> {
    save_provider_settings_at(&resolve_stynx_file("settings.json")?, id, settings)
}

pub fn save_main_provider(label: &str) -> Result<(), SettingsFileError> {
    let path = resolve_stynx_file("settings.json")?;
    update_object_at(&path, |root| {
        root.insert(MAIN_PROVIDER_KEY.into(), Value::String(label.trim().to_string()));
    })
}

fn save_provider_settings_at(path: &Path, id: &str, settings: &ProviderSettings) -> Result<(), SettingsFileError> {
    let entry = serde_json::to_value(settings).unwrap_or_default();
    let is_empty = *settings == ProviderSettings::default();
    update_object_at(path, |root| {
        let providers = root.entry(PROVIDERS_KEY).or_insert_with(|| Value::Object(Map::new()));
        if !providers.is_object() {
            *providers = Value::Object(Map::new());
        }
        let Some(providers) = providers.as_object_mut() else { return };
        if is_empty {
            providers.remove(id);
        } else {
            providers.insert(id.to_string(), entry);
        }
    })
}

pub(crate) fn read_object_at(path: &Path) -> Result<Map<String, Value>, SettingsFileError> {
    let display = path.display().to_string();
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(source) => return Err(SettingsFileError::Read { path: display, source }),
    };
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str(&text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(SettingsFileError::NotObject { path: display }),
        Err(source) => Err(SettingsFileError::Parse { path: display, source }),
    }
}

pub(crate) fn update_object_at(
    path: &Path,
    edit: impl FnOnce(&mut Map<String, Value>),
) -> Result<(), SettingsFileError> {
    let mut root = read_object_at(path)?;
    edit(&mut root);
    let display = path.display().to_string();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| SettingsFileError::Write { path: display.clone(), source })?;
    }
    let text = serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default() + "\n";
    std::fs::write(path, text).map_err(|source| SettingsFileError::Write { path: display, source })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_save_keeps_other_settings_and_removes_empty_entries() {
        let dir = std::env::temp_dir().join(format!("stynx-provider-setup-{}", std::process::id()));
        let path = dir.join("settings.json");
        std::fs::create_dir_all(&dir).expect("the test can create a temp folder");
        std::fs::write(&path, r#"{"main_provider": "claude", "interns": []}"#).expect("the test can write a settings file");

        let ollama = ProviderSettings { is_enabled: true, model: Some("qwen3-coder".into()), ..Default::default() };
        save_provider_settings_at(&path, "ollama", &ollama).expect("the ollama settings save");
        let root = read_object_at(&path).expect("the saved settings file reads back");
        assert_eq!(root["main_provider"], "claude");
        assert_eq!(root["providers"]["ollama"]["enabled"], true);
        assert_eq!(root["providers"]["ollama"]["model"], "qwen3-coder");

        save_provider_settings_at(&path, "ollama", &ProviderSettings::default()).expect("the empty ollama settings save");
        let root = read_object_at(&path).expect("the saved settings file reads back");
        assert!(root["providers"].as_object().is_some_and(Map::is_empty));
        std::fs::remove_dir_all(&dir).ok();
    }
}
