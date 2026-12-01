use std::sync::Arc;

use serde_json::{json, Value};
use stynx_code_errors::AppResult;
use stynx_code_types::{PermissionLevel, Tool};

use crate::client::ApiClient;
use super::{api_err, limit_of, render_lessons, render_session, required_str, resolve_project};

pub struct LessonsTool {
    pub(super) client: Arc<ApiClient>,
    pub(super) project: String,
}

#[async_trait::async_trait]
impl Tool for LessonsTool {
    fn name(&self) -> &str { "lessons" }
    fn description(&self) -> &str {
        "List durable lessons Truncus has distilled for this project (pitfalls, fixes, preferences, conventions), most reinforced first."
    }
    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "limit": { "type": "integer", "description": "Max lessons (default 15, max 50)." },
                "project": { "type": "string", "description": "Scope to a project name. Defaults to the current project." },
                "all": { "type": "boolean", "description": "List lessons across all projects." }
            }
        })
    }
    fn permission_level(&self) -> PermissionLevel { PermissionLevel::ReadOnly }
    fn is_read_only(&self, _input: &Value) -> bool { true }
    async fn run(&self, input: Value) -> AppResult<String> {
        let project = resolve_project(&input, &self.project);
        let resp = self
            .client
            .lessons(project.as_deref(), limit_of(&input, 15))
            .await
            .map_err(api_err)?;
        Ok(render_lessons(&resp.lessons))
    }
}

pub struct RecentSessionsTool {
    pub(super) client: Arc<ApiClient>,
    pub(super) project: String,
}

#[async_trait::async_trait]
impl Tool for RecentSessionsTool {
    fn name(&self) -> &str { "recent_sessions" }
    fn description(&self) -> &str {
        "List your most recent captured sessions (id, project, date, summary). Use to see what you worked on recently."
    }
    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "limit": { "type": "integer", "description": "Max sessions (default 10, max 50)." },
                "project": { "type": "string", "description": "Scope to a project name. Defaults to the current project." },
                "all": { "type": "boolean", "description": "List sessions across all projects." }
            }
        })
    }
    fn permission_level(&self) -> PermissionLevel { PermissionLevel::ReadOnly }
    fn is_read_only(&self, _input: &Value) -> bool { true }
    async fn run(&self, input: Value) -> AppResult<String> {
        let project = resolve_project(&input, &self.project);
        let resp = self
            .client
            .sessions(project.as_deref(), limit_of(&input, 10))
            .await
            .map_err(api_err)?;
        if resp.sessions.is_empty() {
            return Ok("No sessions captured yet.".to_string());
        }
        Ok(resp
            .sessions
            .iter()
            .map(render_session)
            .collect::<Vec<_>>()
            .join("\n\n"))
    }
}

pub struct GetSessionTool {
    pub(super) client: Arc<ApiClient>,
}

#[async_trait::async_trait]
impl Tool for GetSessionTool {
    fn name(&self) -> &str { "get_session" }
    fn description(&self) -> &str {
        "Fetch one captured session by id, with its distilled summary."
    }
    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "session_id": { "type": "string", "description": "The session id to fetch." }
            },
            "required": ["session_id"]
        })
    }
    fn permission_level(&self) -> PermissionLevel { PermissionLevel::ReadOnly }
    fn is_read_only(&self, _input: &Value) -> bool { true }
    async fn run(&self, input: Value) -> AppResult<String> {
        let id = required_str(&input, "session_id")?;
        let meta = self.client.session(id).await.map_err(api_err)?;
        Ok(render_session(&meta))
    }
}
