use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use stynx_core::errors::{AppError, AppResult};
use tokio::fs;

mod persistence;

pub struct FileSessionRepository {
    project_dir: PathBuf,
}

impl FileSessionRepository {
    pub fn new(cwd: &str) -> AppResult<Self> {
        let home = stynx_core::config::resolve_home_dir()
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("cannot determine home directory")))?;
        let slug = build_project_slug(cwd);
        let project_dir = home.join(".stynx-code").join("projects").join(slug);
        Ok(Self { project_dir })
    }

    pub fn with_dir(project_dir: PathBuf) -> Self {
        Self { project_dir }
    }

    fn sessions_dir(&self) -> PathBuf { self.project_dir.join("sessions") }
    fn current_pointer(&self) -> PathBuf { self.project_dir.join("current.txt") }
    fn titles_path(&self) -> PathBuf { self.project_dir.join("titles.json") }
    fn legacy_session_path(&self) -> PathBuf { self.project_dir.join("session.json") }
    fn build_session_path(&self, id: &str) -> PathBuf {
        self.sessions_dir().join(format!("{id}.json"))
    }

    async fn ensure_layout(&self) -> AppResult<()> {
        fs::create_dir_all(self.sessions_dir())
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("mkdir failed: {e}")))?;
        let legacy = self.legacy_session_path();
        let migrated_target = self.build_session_path("legacy");
        if fs::try_exists(&legacy).await.unwrap_or(false)
            && !fs::try_exists(&migrated_target).await.unwrap_or(false)
        {
            if let Err(e) = fs::rename(&legacy, &migrated_target).await {
                tracing::warn!(?legacy, ?migrated_target, error = %e, "legacy session migration failed");
            } else {
                let _ = fs::write(self.current_pointer(), b"legacy").await;
            }
        }
        Ok(())
    }

    async fn read_titles(&self) -> std::collections::HashMap<String, String> {
        match fs::read_to_string(self.titles_path()).await {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => std::collections::HashMap::new(),
        }
    }

    async fn write_titles(&self, titles: &std::collections::HashMap<String, String>) -> AppResult<()> {
        let json = serde_json::to_string_pretty(titles)?;
        fs::write(self.titles_path(), json)
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("write titles failed: {e}")))?;
        Ok(())
    }
}

fn build_project_slug(cwd: &str) -> String {
    let stripped = cwd
        .trim_start_matches('/')
        .trim_start_matches(|c: char| c.is_ascii_alphabetic())
        .trim_start_matches(':')
        .trim_start_matches(['/', '\\']);
    stripped
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' })
        .take(80)
        .collect()
}

fn build_session_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{ms}")
}
