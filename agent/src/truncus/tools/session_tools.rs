use std::sync::Arc;

use serde_json::{json, Value};
use stynx_core::errors::AppResult;
use stynx_core::{PermissionLevel, Tool};

use crate::truncus::client::ApiClient;
use super::{to_tool_error, get_limit, render_lessons, render_session, get_required_text, resolve_project};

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
        let response = self
            .client
            .fetch_lessons(project.as_deref(), get_limit(&input, 15))
            .await
            .map_err(to_tool_error)?;
        Ok(render_lessons(&response.lessons))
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
        let response = self
            .client
            .fetch_truncus_sessions(project.as_deref(), get_limit(&input, 10))
            .await
            .map_err(to_tool_error)?;
        if response.sessions.is_empty() {
            return Ok("No sessions captured yet.".to_string());
        }
        Ok(response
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
        let id = get_required_text(&input, "session_id")?;
        let meta = self.client.fetch_truncus_session(id).await.map_err(to_tool_error)?;
        Ok(render_session(&meta))
    }
}
