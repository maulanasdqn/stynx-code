pub(super) fn get_tool_kind(name: &str) -> &'static str {
    match name {
        "bash" => "command",
        "read" => "read",
        "file_edit" => "edit",
        "file_write" => "write",
        "grep" | "glob" => "search",
        "web_fetch" => "fetch",
        "web_search" => "web search",
        "todo_write" | "todo_read" => "todo update",
        "ask_user_question" => "question",
        n if n == "agent" || n == "explore" || n.starts_with("delegate_to_") => "subagent",
        _ => "tool call",
    }
}

pub(super) fn try_parse(json: &str) -> Option<serde_json::Value> {
    if json.trim().is_empty() { return None; }
    serde_json::from_str(json).ok()
}

pub(super) fn truncate_text(s: &str, max: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub(super) fn extract_first_line(s: &str) -> &str {
    s.lines().next().unwrap_or("")
}

pub fn summarize_tool_input(tool: &str, json: &str, cwd: &str) -> String {
    let parsed = try_parse(json);
    let rel = |path: String| -> String {
        match path.strip_prefix(cwd) {
            Some(rest) if !cwd.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
                let rest = rest.trim_start_matches('/');
                if rest.is_empty() { ".".to_string() } else { rest.to_string() }
            }
            _ => path,
        }
    };
    let get = |k: &str| -> String {
        parsed
            .as_ref()
            .and_then(|v| v.get(k))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    match tool {
        "bash" => {
            if parsed.as_ref().and_then(|v| v.get("list")).and_then(|v| v.as_bool()).unwrap_or(false) {
                return "list background processes".to_string();
            }
            if let Some(h) = parsed.as_ref().and_then(|v| v.get("kill")).and_then(|v| v.as_str()) {
                return format!("kill {h}");
            }
            if let Some(h) = parsed.as_ref().and_then(|v| v.get("status")).and_then(|v| v.as_str()) {
                return format!("status {h}");
            }
            let cmd = get("command");
            if cmd.is_empty() { return String::new(); }
            let bg = parsed.as_ref().and_then(|v| v.get("background")).and_then(|v| v.as_bool()).unwrap_or(false);
            let suffix = if bg { "  &" } else { "" };
            format!("$ {}{suffix}", truncate_text(extract_first_line(&cmd), 140))
        }
        "read" => {
            let path = rel(get("file_path"));
            if path.is_empty() { return String::new(); }
            let offset = parsed.as_ref().and_then(|v| v.get("offset")).and_then(|v| v.as_u64());
            let limit = parsed.as_ref().and_then(|v| v.get("limit")).and_then(|v| v.as_u64());
            match (offset, limit) {
                (Some(o), Some(l)) => format!("{path}:{o}-{}", o + l),
                (Some(o), None) => format!("{path}:{o}-"),
                _ => path,
            }
        }
        "file_write" => {
            let path = rel(get("file_path"));
            let content_len = parsed
                .as_ref()
                .and_then(|v| v.get("content"))
                .and_then(|v| v.as_str())
                .map(|s| s.lines().count())
                .unwrap_or(0);
            if path.is_empty() { return String::new(); }
            if content_len > 0 { format!("{path}  ({content_len} lines)") } else { path }
        }
        "file_edit" => {
            let path = rel(get("file_path"));
            if path.is_empty() { return String::new(); }
            path
        }
        "glob" => {
            let pattern = get("pattern");
            if pattern.is_empty() { return String::new(); }
            truncate_text(&pattern, 140)
        }
        "grep" => {
            let pattern = get("pattern");
            let path = rel(get("path"));
            let mut s = truncate_text(&pattern, 100);
            if !path.is_empty() {
                s.push_str(" in ");
                s.push_str(&truncate_text(&path, 40));
            }
            s
        }
        "web_fetch" | "web_search" => {
            let url = get("url");
            let q = get("query");
            if !url.is_empty() { truncate_text(&url, 140) } else { truncate_text(&q, 140) }
        }
        "delegate_to_intern" => {
            let task = get("task");
            truncate_text(extract_first_line(&task), 140)
        }
        "agent" | "explore" => {
            let task = get("task");
            truncate_text(extract_first_line(&task), 140)
        }
        "todo_write" | "todo_read" => String::new(),
        "ask_user_question" => {
            let single = get("question");
            let first = parsed
                .as_ref()
                .and_then(|v| v.get("questions"))
                .and_then(|q| q.get(0))
                .and_then(|q| q.get("question"))
                .and_then(|q| q.as_str())
                .unwrap_or("");
            let q = if single.is_empty() { first } else { single.as_str() };
            truncate_text(extract_first_line(q), 80)
        }
        _ => {

            parsed
                .as_ref()
                .and_then(|v| v.as_object())
                .and_then(|m| m.values().find_map(|v| v.as_str()))
                .map(|s| truncate_text(extract_first_line(s), 120))
                .unwrap_or_default()
        }
    }
}
