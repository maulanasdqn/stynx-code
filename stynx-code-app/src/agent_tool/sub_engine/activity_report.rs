use super::Activity;

pub(super) fn build_report(act: &Activity) -> String {
    let mut out = build_reply_text(act);
    let truth = build_ground_truth(act, &out);
    out.push_str(&truth);
    out
}

fn build_reply_text(act: &Activity) -> String {
    let has_text = !act.text.trim().is_empty();
    let took_actions = !act.actions.is_empty();

    let mut out = String::new();
    if has_text {
        out.push_str(act.text.trim());
        out.push('\n');
    }
    if took_actions {
        if !out.is_empty() { out.push('\n'); }
        out.push_str("Actions taken:\n");
        for a in &act.actions {
            out.push_str("  • ");
            out.push_str(a);
            out.push('\n');
        }
    }

    if !has_text && !took_actions {
        out.push_str(
            "[FAILED] intern produced no output and took no tool actions — it stalled or refused the task. \
             AUTO-RECOVER NOW (do not ask the user): take over yourself, or try a different intern. \
             Do not re-run this intern with the same task."
        );
    }
    out
}

fn build_ground_truth(act: &Activity, out: &str) -> String {
    let mut truth = String::new();
    truth.push_str("\n\n--- Ground truth (recorded by stynx, not the intern) ---\n");
    truth.push_str(&format!("  read:   {} files {}\n", act.read_paths.len(), format_unique_paths(&act.read_paths)));
    truth.push_str(&format!("  edited: {} files {}\n", act.edited_paths.len(), format_unique_paths(&act.edited_paths)));
    truth.push_str(&format!("  wrote:  {} files {}\n", act.written_paths.len(), format_unique_paths(&act.written_paths)));
    truth.push_str(&format!("  bash:   {} commands\n", act.bash_commands.len()));
    truth.push_str(&format!("  errors: {}\n", act.error_count));

    if out.contains("Files changed:") {
        let claimed_files = extract_claimed_files(out);
        let real_changed: std::collections::HashSet<&str> = act.edited_paths.iter()
            .chain(act.written_paths.iter())
            .map(|s| s.as_str())
            .collect();
        let fake: Vec<&String> = claimed_files.iter()
            .filter(|p| !real_changed.contains(p.as_str()))
            .collect();
        if !fake.is_empty() {
            truth.push_str("\n[UNVERIFIED] these paths were listed under 'Files changed' but no edit/write was recorded — verify before trusting:\n");
            for f in fake {
                truth.push_str(&format!("  • {f}\n"));
            }
        }
    }
    truth
}

fn format_unique_paths(paths: &[String]) -> String {
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut uniq: Vec<&str> = Vec::new();
    for p in paths {
        if seen.insert(p.as_str()) {
            uniq.push(p.as_str());
        }
    }
    if uniq.is_empty() { return String::new(); }
    let preview: Vec<String> = uniq.iter().take(8).map(|s| s.to_string()).collect();
    let more = if uniq.len() > 8 { format!(" (+{} more)", uniq.len() - 8) } else { String::new() };
    format!("[{}{}]", preview.join(", "), more)
}

fn extract_claimed_files(out: &str) -> Vec<String> {
    let mut files = Vec::new();
    let mut in_section = false;
    for line in out.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Files changed:") {
            in_section = true;
            continue;
        }
        if !in_section {
            continue;
        }
        if trimmed.starts_with("Output:") || trimmed.starts_with("Summary:") || trimmed.starts_with("Actions taken:") {
            break;
        }
        if let Some(p) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("• ")) {
            let p = p.trim();
            if p.is_empty() || p.eq_ignore_ascii_case("none") {
                continue;
            }
            let p = p.trim_matches(|c: char| c == '`' || c == '"' || c == '\'');
            if p.starts_with('/') || p.contains('/') {
                files.push(p.to_string());
            }
        }
    }
    files
}
