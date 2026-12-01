pub(super) fn summarize_action(name: &str, input_json: &str, output: &str, is_error: bool) -> String {
    let input = ActionInput { parsed: serde_json::from_str(input_json).ok() };
    let head = summarize_head(name, &input, output);
    let tail = summarize_tail(name, output, is_error);
    format!("{head}{tail}")
}

struct ActionInput {
    parsed: Option<serde_json::Value>,
}

impl ActionInput {
    fn get_text(&self, key: &str) -> String {
        self.parsed
            .as_ref()
            .and_then(|v| v.get(key))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    }

    fn get_number(&self, key: &str) -> Option<u64> {
        self.parsed.as_ref().and_then(|v| v.get(key)).and_then(|v| v.as_u64())
    }

    fn count_lines(&self, key: &str) -> usize {
        self.parsed.as_ref()
            .and_then(|v| v.get(key))
            .and_then(|v| v.as_str())
            .map(|s| s.lines().count())
            .unwrap_or(0)
    }
}

fn summarize_head(name: &str, input: &ActionInput, output: &str) -> String {
    match name {
        "bash" => format!("$ {}", truncate_first_line(&input.get_text("command"), 120)),
        "read" => summarize_read(input),
        "file_write" => {
            let path = input.get_text("file_path");
            let n = input.count_lines("content");
            if n > 0 { format!("write {path} ({n} lines)") } else { format!("write {path}") }
        }
        "file_edit" => {
            let path = input.get_text("file_path");
            let old_n = input.count_lines("old_string");
            let new_n = input.count_lines("new_string");
            format!("edit {path} (-{old_n}/+{new_n})")
        }
        "glob" => {
            let pattern = input.get_text("pattern");
            let n = count_content_lines(output);
            if n > 0 { format!("glob {pattern} → {n} matches") } else { format!("glob {pattern}") }
        }
        "grep" => summarize_grep(input, output),
        other => format!("{other}"),
    }
}

fn summarize_read(input: &ActionInput) -> String {
    let path = input.get_text("file_path");
    let offset = input.get_number("offset");
    let limit = input.get_number("limit");
    match (offset, limit) {
        (Some(o), Some(l)) => format!("read {path}:{o}-{}", o + l),
        (Some(o), None) => format!("read {path}:{o}-"),
        _ => format!("read {path}"),
    }
}

fn summarize_grep(input: &ActionInput, output: &str) -> String {
    let p = input.get_text("pattern");
    let path = input.get_text("path");
    let n = count_content_lines(output);
    let loc = if path.is_empty() { String::new() } else { format!(" in {path}") };
    if n > 0 { format!("grep '{p}'{loc} → {n} hits") } else { format!("grep '{p}'{loc}") }
}

fn summarize_tail(name: &str, output: &str, is_error: bool) -> String {
    if is_error {
        return format!(" ✗ {}", truncate_first_line(output, 120));
    }
    match name {
        "bash" => summarize_line_count(output),
        "read" => summarize_line_count(output),
        _ => String::new(),
    }
}

fn summarize_line_count(out: &str) -> String {
    let n = count_content_lines(out);
    if n > 0 { format!(" → {n} lines") } else { String::new() }
}

fn count_content_lines(text: &str) -> usize {
    text.lines().filter(|l| !l.trim().is_empty()).count()
}

fn truncate_first_line(s: &str, max: usize) -> String {
    let line = s.lines().next().unwrap_or("").trim();
    if line.chars().count() <= max {
        return line.to_string();
    }
    let mut out: String = line.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}
