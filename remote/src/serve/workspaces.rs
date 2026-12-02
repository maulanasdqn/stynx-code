use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

const LIST_FILE: &str = "workspaces.json";
const DESKTOP_FILE: &str = "desktop.json";

#[derive(Default, Serialize, Deserialize)]
struct SavedList {
    #[serde(default)]
    workspaces: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DesktopPrefs {
    #[serde(default)]
    recent_workspaces: Vec<String>,
}

pub(super) struct WorkspaceList {
    file: Option<PathBuf>,
    paths: Mutex<Vec<String>>,
}

impl WorkspaceList {
    pub fn load(stynx_dir: Option<PathBuf>) -> Self {
        let file = stynx_dir.as_ref().map(|dir| dir.join(LIST_FILE));
        let saved = file.as_deref().and_then(read_json::<SavedList>).map(|list| list.workspaces);
        let paths = saved.unwrap_or_else(|| load_desktop_recents(stynx_dir.as_deref()));
        let paths = paths.into_iter().filter(|path| Path::new(path).is_dir()).collect();
        Self { file, paths: Mutex::new(paths) }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<String>> {
        self.paths.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn list(&self) -> Vec<String> {
        self.lock().clone()
    }

    pub fn add(&self, path: &Path) -> Vec<String> {
        let path = path.display().to_string();
        let mut paths = self.lock();
        if !paths.contains(&path) {
            paths.push(path);
            self.save(&paths);
        }
        paths.clone()
    }

    pub fn remove(&self, path: &str) -> Vec<String> {
        let mut paths = self.lock();
        paths.retain(|known| known != path);
        self.save(&paths);
        paths.clone()
    }

    fn save(&self, paths: &[String]) {
        let Some(file) = &self.file else { return };
        let list = SavedList { workspaces: paths.to_vec() };
        let Ok(text) = serde_json::to_string_pretty(&list) else { return };
        if let Err(err) = std::fs::write(file, text) {
            log_save_failure(file, &err);
        }
    }
}

fn load_desktop_recents(stynx_dir: Option<&Path>) -> Vec<String> {
    let prefs = stynx_dir.and_then(|dir| read_json::<DesktopPrefs>(&dir.join(DESKTOP_FILE)));
    prefs.map(|prefs| prefs.recent_workspaces).unwrap_or_default()
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn log_save_failure(file: &Path, err: &std::io::Error) {
    tracing::warn!("Could not save the workspace list to {}: {err}", file.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_saves_added_and_removed_folders() {
        let dir = std::env::temp_dir().join(format!("stynx-workspaces-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the test folder exists");
        let list = WorkspaceList::load(Some(dir.clone()));
        assert_eq!(list.add(&dir), vec![dir.display().to_string()]);
        assert_eq!(list.add(&dir).len(), 1);
        let reloaded = WorkspaceList::load(Some(dir.clone()));
        assert_eq!(reloaded.list(), vec![dir.display().to_string()]);
        assert!(reloaded.remove(&dir.display().to_string()).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
