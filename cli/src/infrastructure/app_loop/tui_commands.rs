use crate::tui::dialogs::open_session_list;

use super::AppLoop;

const THOUSAND: f64 = 1_000.0;
const MILLION: f64 = 1_000_000.0;
const PERCENT: f64 = 100.0;

fn format_tokens(count: u64) -> String {
    let value = count as f64;
    if value >= MILLION {
        format!("{:.1}M", value / MILLION)
    } else if value >= THOUSAND {
        format!("{:.1}k", value / THOUSAND)
    } else {
        count.to_string()
    }
}

impl AppLoop {
    pub(super) async fn run_tui_command(&mut self, trimmed: &str) -> bool {
        match trimmed {
            "/compact" => self.run_command("session.compact").await,
            "/cost" => self.show_cost(),
            "/files" => self.show_pinned_files(),
            "/session" => open_session_list(&mut self.tui.state),
            "/add" => self.tui.state.toasts.show_warning("usage: /add <path>"),
            _ => return self.run_argument_command(trimmed).await,
        }
        true
    }

    async fn run_argument_command(&mut self, trimmed: &str) -> bool {
        if let Some(id) = trimmed.strip_prefix("/session ").map(str::trim).filter(|id| !id.is_empty()) {
            self.load_session(id.to_string()).await;
            return true;
        }
        if let Some(path) = trimmed.strip_prefix("/add ").map(str::trim).filter(|path| !path.is_empty()) {
            self.add_pinned_file(path);
            return true;
        }
        false
    }

    fn show_cost(&mut self) {
        let state = &self.tui.state;
        let window = state.context_window.max(1);
        let percent = state.last_input_tokens as f64 / window as f64 * PERCENT;
        let summary = format!(
            "usage: ↑{} input · ↓{} output · {percent:.0}% of {} context · ${:.2}",
            format_tokens(state.total_input),
            format_tokens(state.total_output),
            format_tokens(window),
            state.total_cost,
        );
        self.tui.state.push_system_message(summary);
    }

    fn show_pinned_files(&mut self) {
        if self.pinned_files.is_empty() {
            self.tui.state.push_system_message("no pinned files. Use /add <path> to pin a file.");
            return;
        }
        let list: Vec<String> = self.pinned_files.iter().map(|path| format!("  · {path}")).collect();
        self.tui.state.push_system_message(format!("pinned files:\n{}", list.join("\n")));
    }

    fn add_pinned_file(&mut self, path: &str) {
        if !std::path::Path::new(path).exists() {
            self.tui.state.toasts.show_error(format!("file not found: {path}. Check the path and try again."));
            return;
        }
        if !self.pinned_files.iter().any(|pinned| pinned == path) {
            self.pinned_files.push(path.to_string());
        }
        self.tui.state.toasts.show_success(format!("pinned {path} to every message"));
    }
}
