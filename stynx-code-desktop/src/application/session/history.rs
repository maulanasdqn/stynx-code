use stynx_code_types::Conversation;

use super::Session;

impl Session {
    pub async fn list_sessions(&self) -> Vec<crate::domain::models::SessionSummary> {
        self.session_repo
            .list()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|summary| crate::domain::models::SessionSummary {
                id: summary.id,
                title: summary.title,
                updated_at: summary.updated_at,
                message_count: summary.message_count as u32,
            })
            .collect()
    }

    pub async fn load_session(&self, id: &str) -> Vec<crate::domain::models::Turn> {
        let loaded = self.session_repo.load(id).await.ok().flatten();
        let _ = self.session_repo.set_current(id).await;
        let Some(mut conversation) = loaded else { return Vec::new() };
        if conversation.system.is_none() {
            conversation.system = Some(self.system_prompt.clone());
        }
        let turns = crate::application::replay::replay(&conversation);
        *self.current_session_id.lock().unwrap() = Some(id.to_string());
        *self.conversation.lock().await = conversation;
        turns
    }

    pub async fn new_session(&self) {
        *self.current_session_id.lock().unwrap() = None;
        *self.conversation.lock().await =
            Conversation { system: Some(self.system_prompt.clone()), messages: Vec::new() };
    }

    pub async fn delete_session(&self, id: &str) {
        let _ = self.session_repo.delete(id).await;
    }
}
