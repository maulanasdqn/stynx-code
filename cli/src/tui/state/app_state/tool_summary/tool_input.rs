use super::{extract_first_line, truncate_text};

pub(super) struct ToolInput<'a> {
    pub(super) parsed: Option<serde_json::Value>,
    pub(super) cwd: &'a str,
}

impl ToolInput<'_> {
    fn find_field(&self, key: &str) -> Option<&serde_json::Value> {
        self.parsed.as_ref().and_then(|value| value.get(key))
    }

    pub(super) fn get_text(&self, key: &str) -> String {
        self.find_field(key)
            .and_then(|value| value.as_str())
            .map(|text| text.to_string())
            .unwrap_or_default()
    }

    pub(super) fn get_path(&self, key: &str) -> String {
        build_relative_path(self.get_text(key), self.cwd)
    }

    pub(super) fn summarize_bash(&self) -> String {
        if self.find_field("list").and_then(|value| value.as_bool()).unwrap_or(false) {
            return "list background processes".to_string();
        }
        if let Some(handle) = self.find_field("kill").and_then(|value| value.as_str()) {
            return format!("kill {handle}");
        }
        if let Some(handle) = self.find_field("status").and_then(|value| value.as_str()) {
            return format!("status {handle}");
        }
        let cmd = self.get_text("command");
        if cmd.is_empty() { return String::new(); }
        let bg = self.find_field("background").and_then(|value| value.as_bool()).unwrap_or(false);
        let suffix = if bg { "  &" } else { "" };
        format!("$ {}{suffix}", truncate_text(extract_first_line(&cmd), 140))
    }

    pub(super) fn summarize_read(&self) -> String {
        let path = self.get_path("file_path");
        if path.is_empty() { return String::new(); }
        let offset = self.find_field("offset").and_then(|value| value.as_u64());
        let limit = self.find_field("limit").and_then(|value| value.as_u64());
        match (offset, limit) {
            (Some(start), Some(count)) => format!("{path}:{start}-{}", start + count),
            (Some(start), None) => format!("{path}:{start}-"),
            _ => path,
        }
    }

    pub(super) fn summarize_file_write(&self) -> String {
        let path = self.get_path("file_path");
        let content_len = self
            .find_field("content")
            .and_then(|value| value.as_str())
            .map(|text| text.lines().count())
            .unwrap_or(0);
        if path.is_empty() { return String::new(); }
        if content_len > 0 { format!("{path}  ({content_len} lines)") } else { path }
    }

    pub(super) fn summarize_grep(&self) -> String {
        let pattern = self.get_text("pattern");
        let path = self.get_path("path");
        let mut summary = truncate_text(&pattern, 100);
        if !path.is_empty() {
            summary.push_str(" in ");
            summary.push_str(&truncate_text(&path, 40));
        }
        summary
    }

    pub(super) fn summarize_question(&self) -> String {
        let single = self.get_text("question");
        let first = self
            .find_field("questions")
            .and_then(|questions| questions.get(0))
            .and_then(|question| question.get("question"))
            .and_then(|question| question.as_str())
            .unwrap_or("");
        let question = if single.is_empty() { first } else { single.as_str() };
        truncate_text(extract_first_line(question), 80)
    }

    pub(super) fn summarize_other(&self) -> String {
        self.parsed
            .as_ref()
            .and_then(|value| value.as_object())
            .and_then(|object| object.values().find_map(|value| value.as_str()))
            .map(|text| truncate_text(extract_first_line(text), 120))
            .unwrap_or_default()
    }
}

fn build_relative_path(path: String, cwd: &str) -> String {
    match path.strip_prefix(cwd) {
        Some(rest) if !cwd.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
            let rest = rest.trim_start_matches('/');
            if rest.is_empty() { ".".to_string() } else { rest.to_string() }
        }
        _ => path,
    }
}
