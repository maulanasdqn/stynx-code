use std::sync::Arc;

use stynx_code_errors::{AppError, AppResult};
use stynx_code_types::{PermissionLevel, SearchReadFlags, Tool};
use serde_json::{Value, json};

use super::task_store::TaskStore;

pub struct TaskListTool {
    store: Arc<dyn TaskStore>,
}

impl TaskListTool {
    pub fn new(store: Arc<dyn TaskStore>) -> Self {
        Self { store }
    }
}

#[async_trait::async_trait]
impl Tool for TaskListTool {
    fn name(&self) -> &str {
        "task_list"
    }

    fn description(&self) -> &str {
        "List all active (non-deleted) tasks. Returns a JSON array of task objects."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {}
        })
    }

    fn permission_level(&self) -> PermissionLevel {
        PermissionLevel::ReadOnly
    }

    fn is_read_only(&self, _input: &Value) -> bool { true }
    fn is_concurrent_safe(&self, _input: &Value) -> bool { true }

    fn get_search_read_flags(&self, _input: &Value) -> SearchReadFlags {
        SearchReadFlags { is_search: false, is_read: false, is_list: true }
    }

    async fn run(&self, _input: Value) -> AppResult<String> {
        let tasks = self.store.list().await?;

        serde_json::to_string_pretty(&tasks)
            .map_err(|e| AppError::Tool(format!("failed to serialize tasks: {e}")))
    }
}
