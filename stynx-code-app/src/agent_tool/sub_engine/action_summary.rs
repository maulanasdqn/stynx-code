pub(super) fn summarize_action(name: &str, input_json: &str, output: &str, is_error: bool) -> String {
    let parsed: Option<serde_json::Value> = serde_json::from_str(input_json).ok();
    let get_text = |k: &str| -> String {
        parsed
            .as_ref()
            .and_then(|v| v.get(k))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };

    let result_hint = |out: &str| -> String {
        let n = out.lines().filter(|l| !l.trim().is_empty()).count();
        if n > 0 { format!(" → {n} lines") } else { String::new() }
    };

    let head = match name {
        "bash" => format!("$ {}", truncate_first_line(&get_text("command"), 120)),
        "read" => {
            let path = get_text("file_path");
            let offset = parsed.as_ref().and_then(|v| v.get("offset")).and_then(|v| v.as_u64());
            let limit = parsed.as_ref().and_then(|v| v.get("limit")).and_then(|v| v.as_u64());
            match (offset, limit) {
                (Some(o), Some(l)) => format!("read {path}:{o}-{}", o + l),
                (Some(o), None) => format!("read {path}:{o}-"),
                _ => format!("read {path}"),
            }
        }
        "file_write" => {
            let path = get_text("file_path");
            let n = parsed.as_ref()
                .and_then(|v| v.get("content"))
                .and_then(|v| v.as_str())
                .map(|s| s.lines().count())
                .unwrap_or(0);
            if n > 0 { format!("write {path} ({n} lines)") } else { format!("write {path}") }
        }
        "file_edit" => {
            let path = get_text("file_path");
            let old_n = parsed.as_ref()
                .and_then(|v| v.get("old_string"))
                .and_then(|v| v.as_str())
                .map(|s| s.lines().count())
                .unwrap_or(0);
            let new_n = parsed.as_ref()
                .and_then(|v| v.get("new_string"))
                .and_then(|v| v.as_str())
                .map(|s| s.lines().count())
                .unwrap_or(0);
            format!("edit {path} (-{old_n}/+{new_n})")
        }
        "glob" => {
            let pattern = get_text("pattern");
            let n = output.lines().filter(|l| !l.trim().is_empty()).count();
            if n > 0 { format!("glob {pattern} → {n} matches") } else { format!("glob {pattern}") }
        }
        "grep" => {
            let p = get_text("pattern");
            let path = get_text("path");
            let n = output.lines().filter(|l| !l.trim().is_empty()).count();
            let loc = if path.is_empty() { String::new() } else { format!(" in {path}") };
            if n > 0 { format!("grep '{p}'{loc} → {n} hits") } else { format!("grep '{p}'{loc}") }
        }
        other => format!("{other}"),
    };
    let tail = if is_error {
        format!(" ✗ {}", truncate_first_line(output, 120))
    } else {
        match name {
            "bash" => result_hint(output),
            "read" => result_hint(output),
            _ => String::new(),
        }
    };
    format!("{head}{tail}")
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
