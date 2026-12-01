use std::collections::HashMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

use async_trait::async_trait;
use stynx_core::errors::{AppError, AppResult};
use stynx_core::Conversation;
use tokio::fs;

use crate::sessions::domain::{SessionRepository, SessionSummary};
use super::{FileSessionRepository, build_session_id};

fn extract_title(conv: &Conversation) -> String {
    for msg in &conv.messages {
        if matches!(msg.role, stynx_core::Role::User) {
            for block in &msg.content {
                if let stynx_core::ContentBlock::Text { text } = block {
                    let t = text.trim();
                    if !t.is_empty() {
                        let line = t.lines().next().unwrap_or("").trim();
                        let mut s: String = line.chars().take(60).collect();
                        if line.chars().count() > 60 {
                            s.push('…');
                        }
                        if !s.is_empty() { return s; }
                    }
                }
            }
        }
    }
    "Untitled session".to_string()
}

async fn load_summary(entry: &fs::DirEntry, titles: &HashMap<String, String>) -> Option<SessionSummary> {
    let path = entry.path();
    if path.extension().and_then(|s| s.to_str()) != Some("json") { return None; }
    let id = path.file_stem().and_then(|s| s.to_str())?.to_string();
    let meta = entry.metadata().await.ok()?;
    let updated_at = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (title, message_count) = load_title_and_count(&path, &id, titles).await;
    Some(SessionSummary { id, title, updated_at, message_count })
}

async fn load_title_and_count(path: &Path, id: &str, titles: &HashMap<String, String>) -> (String, usize) {
    match fs::read_to_string(path).await {
        Ok(s) => match serde_json::from_str::<Conversation>(&s) {
            Ok(c) => {
                let title = titles
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| extract_title(&c));
                (title, c.messages.len())
            }
            Err(_) => (titles.get(id).cloned().unwrap_or_else(|| id.to_string()), 0),
        },
        Err(_) => (titles.get(id).cloned().unwrap_or_else(|| id.to_string()), 0),
    }
}

#[async_trait]
impl SessionRepository for FileSessionRepository {
    async fn save(&self, session_id: Option<&str>, conversation: &Conversation) -> AppResult<String> {
        self.ensure_layout().await?;
        let id = match session_id {
            Some(s) => s.to_string(),
            None => match self.current().await? {
                Some(s) => s,
                None => {
                    let id = build_session_id();
                    let _ = self.set_current(&id).await;
                    id
                }
            },
        };
        let json = serde_json::to_string_pretty(conversation)?;
        let path = self.build_session_path(&id);
        let staging_path = path.with_extension("json.tmp");
        fs::write(&staging_path, json.as_bytes())
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("write failed: {e}")))?;
        fs::rename(&staging_path, &path)
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("rename failed: {e}")))?;
        Ok(id)
    }

    async fn load(&self, session_id: &str) -> AppResult<Option<Conversation>> {
        self.ensure_layout().await?;
        let path = self.build_session_path(session_id);
        if !fs::try_exists(&path).await.unwrap_or(false) {
            return Ok(None);
        }
        let session_json = fs::read_to_string(&path)
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("read failed: {e}")))?;
        let conversation: Conversation = serde_json::from_str(&session_json)?;
        Ok(Some(conversation))
    }

    async fn load_latest(&self) -> AppResult<Option<Conversation>> {
        self.ensure_layout().await?;
        if let Some(id) = self.current().await? {
            if let Some(c) = self.load(&id).await? {
                return Ok(Some(c));
            }
        }
        let list = self.list().await.unwrap_or_default();
        if let Some(first) = list.first() {
            return self.load(&first.id).await;
        }
        Ok(None)
    }

    async fn list(&self) -> AppResult<Vec<SessionSummary>> {
        self.ensure_layout().await?;
        let titles = self.read_titles().await;
        let mut out: Vec<SessionSummary> = Vec::new();
        let mut entries = match fs::read_dir(self.sessions_dir()).await {
            Ok(e) => e,
            Err(_) => return Ok(out),
        };
        loop {
            let entry = match entries.next_entry().await {
                Ok(Some(e)) => e,
                Ok(None) => break,
                Err(_) => continue,
            };
            if let Some(summary) = load_summary(&entry, &titles).await {
                out.push(summary);
            }
        }
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(out)
    }

    async fn new_session_id(&self) -> AppResult<String> {
        self.ensure_layout().await?;
        Ok(build_session_id())
    }

    async fn set_current(&self, session_id: &str) -> AppResult<()> {
        self.ensure_layout().await?;
        fs::write(self.current_pointer(), session_id.as_bytes())
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("write current failed: {e}")))?;
        Ok(())
    }

    async fn current(&self) -> AppResult<Option<String>> {
        match fs::read_to_string(self.current_pointer()).await {
            Ok(s) => {
                let trimmed = s.trim();
                if trimmed.is_empty() { Ok(None) } else { Ok(Some(trimmed.to_string())) }
            }
            Err(_) => Ok(None),
        }
    }

    async fn delete(&self, session_id: &str) -> AppResult<()> {
        let path = self.build_session_path(session_id);
        if fs::try_exists(&path).await.unwrap_or(false) {
            fs::remove_file(&path)
                .await
                .map_err(|e| AppError::Internal(anyhow::anyhow!("delete failed: {e}")))?;
        }
        if self.current().await?.as_deref() == Some(session_id) {
            let _ = fs::remove_file(self.current_pointer()).await;
        }
        let mut titles = self.read_titles().await;
        if titles.remove(session_id).is_some() {
            let _ = self.write_titles(&titles).await;
        }
        Ok(())
    }

    async fn rename(&self, session_id: &str, title: &str) -> AppResult<()> {
        let mut titles = self.read_titles().await;
        titles.insert(session_id.to_string(), title.to_string());
        self.write_titles(&titles).await
    }
}
