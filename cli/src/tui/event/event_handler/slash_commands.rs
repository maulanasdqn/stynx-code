use crate::tui::state::AppState;

const COMMANDS: &[(&str, &str)] = &[
    ("/add",         "Pin a file path to every message"),
    ("/commit",      "Generate a commit message from the diff"),
    ("/compact",     "Compact context to save tokens"),
    ("/config",      "Show merged config"),
    ("/copy",        "Copy last response to clipboard"),
    ("/cost",        "Show token usage and cost"),
    ("/diff",        "Show git diff"),
    ("/effort",      "Set effort: low/medium/high/max"),
    ("/exit",        "Exit session"),
    ("/export",      "Export conversation to markdown"),
    ("/fast",        "Toggle fast mode (haiku)"),
    ("/files",       "List pinned files"),
    ("/help",        "Show help"),
    ("/intern",      "Delegate task to intern (DeepSeek)"),
    ("/intern-bench", "Benchmark & rank interns by capability"),
    ("/memory",      "Show CLAUDE.md"),
    ("/mode",        "Cycle permission mode"),
    ("/model",       "Switch model"),
    ("/permissions", "Show allow / deny rules"),
    ("/plan",        "Toggle plan mode"),
    ("/quit",        "Exit session"),
    ("/review",      "Review current git diff"),
    ("/rewind",      "Remove last n exchanges"),
    ("/session",     "Open the session list, or load a session by id"),
    ("/skills",      "List available skills"),
    ("/status",      "Show git status"),
    ("/think",       "Toggle extended thinking"),
    ("/usage",       "Show plan usage limits"),
    ("/version",     "Show version"),
];

pub(super) fn update_suggestion(state: &mut AppState) {
    let buf = state.input.buffer.clone();
    if buf.starts_with('/') && !buf.contains(' ') {
        let matches: Vec<(String, String)> = COMMANDS
            .iter()
            .filter(|(c, _)| c.starts_with(buf.as_str()) && *c != buf.as_str())
            .map(|(c, d)| ((*c).to_string(), (*d).to_string()))
            .collect();
        state.input.suggestion = if matches.len() == 1 {
            matches[0].0[buf.len()..].to_string()
        } else {
            String::new()
        };
        state.input.slash_matches = matches;
        if state.input.slash_selected >= state.input.slash_matches.len() {
            state.input.slash_selected = 0;
        }
    } else {
        state.input.suggestion = String::new();
        state.input.slash_matches.clear();
        state.input.slash_selected = 0;
    }
}
