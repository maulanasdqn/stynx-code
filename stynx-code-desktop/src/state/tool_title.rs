const TOOL_TITLE_CHARS: usize = 80;

/// The short label shown on a tool card while its JSON input streams in.
pub fn title_for(name: &str, input: &str) -> Option<String> {
    match name {
        "bash" => truncate(input_field(input, &["command"])),
        "file_write" | "file_edit" | "read" => input_field(input, &["path", "file_path"])
            .map(|path| path.rsplit('/').next().unwrap_or(&path).to_string()),
        "glob" | "grep" => input_field(input, &["pattern", "query"]),
        "web_fetch" | "web_search" => input_field(input, &["url", "query"]),
        _ if name.starts_with("delegate_to_") => truncate(input_field(input, &["task"])),
        _ => None,
    }
}

/// Reads the first string value for any of `keys` out of possibly-partial
/// JSON. Tool input arrives in chunks, so a full parse fails until the end.
pub fn input_field(json: &str, keys: &[&str]) -> Option<String> {
    for key in keys {
        let marker = format!("\"{key}\"");
        let Some(at) = json.find(&marker) else { continue };
        let rest = &json[at + marker.len()..];
        let Some(colon) = rest.find(':') else { continue };
        let rest = &rest[colon + 1..];
        let Some(open) = rest.find('"') else { continue };
        let rest = &rest[open + 1..];
        let Some(close) = rest.find('"') else { continue };
        return Some(rest[..close].to_string());
    }
    None
}

fn truncate(value: Option<String>) -> Option<String> {
    let value = value?;
    if value.is_empty() {
        return None;
    }
    Some(value.chars().take(TOOL_TITLE_CHARS).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_fields_from_partial_json() {
        assert_eq!(input_field(r#"{"command": "ls -la", "#, &["command"]).as_deref(), Some("ls -la"));
        assert_eq!(input_field(r#"{"command": "ls"#, &["command"]), None);
        assert_eq!(input_field(r#"{"file_path":"/a/b.rs"}"#, &["path", "file_path"]).as_deref(), Some("/a/b.rs"));
    }

    #[test]
    fn titles_use_file_names_and_truncate_commands() {
        assert_eq!(title_for("read", r#"{"path":"/a/b.rs"}"#).as_deref(), Some("b.rs"));
        let long = format!(r#"{{"command":"{}"}}"#, "x".repeat(100));
        assert_eq!(title_for("bash", &long).map(|t| t.len()), Some(80));
        assert_eq!(title_for("todo_write", "{}"), None);
    }
}
