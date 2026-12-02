use std::collections::HashMap;
use std::path::PathBuf;

use crate::provider::SettingsFileError;

const KEYS_FILE: &str = "keys.json";

fn resolve_keys_path() -> Option<PathBuf> {
    stynx_core::config::resolve_home_dir().map(|home| home.join(".stynx").join(KEYS_FILE))
}

pub fn load_key_file() -> HashMap<String, String> {
    resolve_keys_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn apply_persisted_keys() {
    for (env_name, value) in load_key_file() {
        let already_set = std::env::var(&env_name)
            .ok()
            .filter(|existing| !existing.trim().is_empty())
            .is_some();
        if !already_set {
            unsafe { std::env::set_var(&env_name, &value) };
        }
    }
}

pub fn save_provider_key(env_name: &str, value: &str) -> Result<(), String> {
    let path = resolve_keys_path().ok_or("cannot determine home directory")?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let mut keys = load_key_file();
    keys.insert(env_name.to_string(), value.to_string());
    let body = serde_json::to_string_pretty(&keys).map_err(|error| error.to_string())?;
    std::fs::write(&path, body).map_err(|error| error.to_string())?;
    unsafe { std::env::set_var(env_name, value) };
    Ok(())
}

pub fn remove_provider_key(env_name: &str) -> Result<(), SettingsFileError> {
    let path = crate::provider::resolve_stynx_file(KEYS_FILE)?;
    let saved = load_key_file().remove(env_name);
    crate::provider::update_object_at(&path, |keys| {
        keys.remove(env_name);
    })?;
    let is_from_file = saved.is_some_and(|value| std::env::var(env_name).ok() == Some(value));
    if is_from_file {
        unsafe { std::env::remove_var(env_name) };
    }
    Ok(())
}
