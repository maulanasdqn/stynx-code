use std::sync::Arc;

use serde_json::{json, Value};
use stynx_core::errors::{AppError, AppResult};
use stynx_core::Tool;

use crate::truncus::client::ApiClient;
use crate::truncus::config::Config;
use crate::truncus::dto::{Lesson, SearchHit, SessionMeta};
use crate::truncus::project::extract_project_name;
use crate::truncus::util::{format_date, truncate};

mod search_tools;
mod session_tools;

use search_tools::{KnowledgeSearchTool, MemorySearchTool};
use session_tools::{GetSessionTool, LessonsTool, RecentSessionsTool};

pub fn build_memory_tools(cwd: &str) -> Vec<Arc<dyn Tool>> {
    let Some(cfg) = Config::load() else {
        return Vec::new();
    };
    let client = Arc::new(ApiClient::new(&cfg));
    let project = extract_project_name(cwd);
    vec![
        Arc::new(MemorySearchTool { client: client.clone(), project: project.clone() }),
        Arc::new(RecentSessionsTool { client: client.clone(), project: project.clone() }),
        Arc::new(GetSessionTool { client: client.clone() }),
        Arc::new(LessonsTool { client: client.clone(), project: project.clone() }),
        Arc::new(KnowledgeSearchTool { client, project }),
    ]
}

fn to_tool_error(e: String) -> AppError {
    AppError::Tool(format!("truncus: {e}"))
}

fn resolve_project(input: &Value, default: &str) -> Option<String> {
    if input.get("all").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    match input.get("project").and_then(Value::as_str) {
        Some(p) if !p.trim().is_empty() => Some(p.to_string()),
        _ => Some(default.to_string()),
    }
}

fn get_limit(input: &Value, default: usize) -> usize {
    input
        .get("limit")
        .and_then(Value::as_u64)
        .map(|n| (n as usize).clamp(1, 50))
        .unwrap_or(default)
}

fn get_required_text<'a>(input: &'a Value, key: &str) -> AppResult<&'a str> {
    input
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Tool(format!("truncus: `{key}` is required")))
}

fn search_props() -> Value {
    json!({
        "query": { "type": "string", "description": "Natural-language search query." },
        "limit": { "type": "integer", "description": "Max results (default 8, max 50)." },
        "project": { "type": "string", "description": "Scope to a project name. Defaults to the current project." },
        "all": { "type": "boolean", "description": "Search across all projects instead of just the current one." }
    })
}

fn render_hits(hits: &[SearchHit]) -> String {
    if hits.is_empty() {
        return "No matches.".to_string();
    }
    hits.iter()
        .map(|h| {
            format!(
                "[{} · {} · {} · score {:.2}]\n{}",
                h.project,
                h.kind,
                format_date(h.ended_at),
                h.score,
                truncate(&h.text, 800)
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn render_lessons(lessons: &[Lesson]) -> String {
    if lessons.is_empty() {
        return "No lessons recorded yet.".to_string();
    }
    lessons
        .iter()
        .map(|l| {
            format!(
                "- [{}] {} (seen {}×, confidence {:.2})\n  {}",
                l.category, l.title, l.times_seen, l.confidence, l.insight
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn render_session(m: &SessionMeta) -> String {
    let summary = m.summary.clone().unwrap_or_else(|| "(no summary)".to_string());
    format!(
        "session {} · {} · {} · {} [{}] · {} chunks\n{}",
        m.id,
        m.project,
        m.machine,
        format_date(m.ended_at),
        m.status,
        m.chunk_count,
        summary
    )
}
