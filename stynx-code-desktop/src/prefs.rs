use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const MAX_RECENTS: usize = 12;

/// Window-level preferences that the web build kept in `localStorage`.
/// Stored next to the other stynx settings in `~/.stynx/desktop.json`.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    #[serde(default)]
    pub recent_workspaces: Vec<String>,
    #[serde(default)]
    pub code_mode: bool,
}

fn path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".stynx").join("desktop.json"))
}

impl Prefs {
    pub fn load() -> Self {
        let Some(path) = path() else { return Self::default() };
        let mut prefs: Prefs = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        prefs.recent_workspaces.retain(|path| !path.is_empty() && path != "/");
        prefs
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn remember_workspace(&mut self, path: &str) {
        if path.is_empty() || path == "/" {
            return;
        }
        self.recent_workspaces.retain(|existing| existing != path);
        self.recent_workspaces.insert(0, path.to_string());
        self.recent_workspaces.truncate(MAX_RECENTS);
        self.save();
    }

    pub fn forget_workspace(&mut self, path: &str) {
        self.recent_workspaces.retain(|existing| existing != path);
        self.save();
    }

    pub fn set_code_mode(&mut self, code_mode: bool) {
        self.code_mode = code_mode;
        self.save();
    }
}
