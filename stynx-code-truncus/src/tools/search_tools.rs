use std::sync::Arc;

use serde_json::{json, Value};
use stynx_code_errors::AppResult;
use stynx_code_types::{PermissionLevel, Tool};

use crate::client::ApiClient;
use super::{api_err, limit_of, render_hits, required_str, resolve_project, search_props};

pub struct MemorySearchTool {
    pub(super) client: Arc<ApiClient>,
    pub(super) project: String,
}

#[async_trait::async_trait]
impl Tool for MemorySearchTool {
    fn name(&self) -> &str { "memory_search" }
    fn description(&self) -> &str {
        "Semantic search over your past session summaries and conversation chunks (Truncus memory). Use to recall prior work, decisions, or how something was done before."
    }
    fn input_schema(&self) -> Value {
        json!({ "type": "object", "properties": search_props(), "required": ["query"] })
    }
    fn permission_level(&self) -> PermissionLevel { PermissionLevel::ReadOnly }
    fn is_read_only(&self, _input: &Value) -> bool { true }
    async fn run(&self, input: Value) -> AppResult<String> {
        let query = required_str(&input, "query")?;
        let project = resolve_project(&input, &self.project);
        let resp = self
            .client
            .search(query, project.as_deref(), limit_of(&input, 8))
            .await
            .map_err(api_err)?;
        Ok(render_hits(&resp.hits))
    }
}

pub struct KnowledgeSearchTool {
    pub(super) client: Arc<ApiClient>,
    pub(super) project: String,
}

#[async_trait::async_trait]
impl Tool for KnowledgeSearchTool {
    fn name(&self) -> &str { "knowledge_search" }
    fn description(&self) -> &str {
        "Semantic search over the project's knowledge base (notes synced from a vault). Use to pull reference material on demand instead of loading whole documents."
    }
    fn input_schema(&self) -> Value {
        json!({ "type": "object", "properties": search_props(), "required": ["query"] })
    }
    fn permission_level(&self) -> PermissionLevel { PermissionLevel::ReadOnly }
    fn is_read_only(&self, _input: &Value) -> bool { true }
    async fn run(&self, input: Value) -> AppResult<String> {
        let query = required_str(&input, "query")?;
        let project = resolve_project(&input, &self.project);
        let resp = self
            .client
            .knowledge(query, project.as_deref(), limit_of(&input, 8))
            .await
            .map_err(api_err)?;
        Ok(render_hits(&resp.hits))
    }
}
