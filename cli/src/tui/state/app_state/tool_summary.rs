mod tool_input;

use tool_input::ToolInput;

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
    let input = ToolInput { parsed: try_parse(json), cwd };
    match tool {
        "bash" => input.summarize_bash(),
        "read" => input.summarize_read(),
        "file_write" => input.summarize_file_write(),
        "file_edit" => {
            let path = input.get_path("file_path");
            if path.is_empty() { return String::new(); }
            path
        }
        "glob" => {
            let pattern = input.get_text("pattern");
            if pattern.is_empty() { return String::new(); }
            truncate_text(&pattern, 140)
        }
        "grep" => input.summarize_grep(),
        "web_fetch" | "web_search" => {
            let url = input.get_text("url");
            let q = input.get_text("query");
            if !url.is_empty() { truncate_text(&url, 140) } else { truncate_text(&q, 140) }
        }
        "delegate_to_intern" => {
            let task = input.get_text("task");
            truncate_text(extract_first_line(&task), 140)
        }
        "agent" | "explore" => {
            let task = input.get_text("task");
            truncate_text(extract_first_line(&task), 140)
        }
        "todo_write" | "todo_read" => String::new(),
        "ask_user_question" => input.summarize_question(),
        _ => input.summarize_other(),
    }
}
