use std::sync::Arc;

use stynx_code_types::PermissionMode;

use crate::infrastructure::agent_tool::InternTool;
use crate::infrastructure::intern_bench;

use super::AppLoop;

impl AppLoop {
    pub(super) async fn run_bench_command(&mut self, rest: &str) {
        if self.intern_tools.is_empty() {
            self.tui.state.push_system_message(
                "no interns configured. add `interns` to .stynx/settings.json, \
or set DEEPSEEK_API_KEY / OPENROUTER_API_KEY in .env and restart.",
            );
            return;
        }
        let filter = if rest.is_empty() { None } else { Some(rest) };
        let count = match filter {
            Some(f) => self.intern_tools.iter().filter(|t| t.label().eq_ignore_ascii_case(f)).count(),
            None => self.intern_tools.len(),
        };
        self.tui.state.push_system_message(format!(
            "🏁 benchmarking {count} intern(s) on {} tasks — this blocks the UI for a few minutes \
(auto-accept is forced on during the run, then restored)…",
            intern_bench::BENCH_TASKS.len(),
        ));
        self.tui.draw().ok();

        let previous_mode = PermissionMode::load(&self.mode_flag);
        PermissionMode::AutoAccept.apply_to(&self.mode_flag);

        let (summary, markdown) = intern_bench::run_intern_bench(
            &self.intern_tools,
            self.provider.clone(),
            self.permission.clone(),
            self.mode_flag.clone(),
            self.config.hooks.clone(),
            filter,
        ).await;

        previous_mode.apply_to(&self.mode_flag);

        self.write_bench_report(&markdown);
        self.tui.state.push_system_message(summary);
    }

    fn write_bench_report(&mut self, markdown: &str) {
        let report_path = std::path::Path::new(&self.cwd).join(".stynx").join("intern-bench.md");
        if let Some(dir) = report_path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(&report_path, markdown) {
            self.tui.state.push_system_message(format!("(couldn't write report file: {e})"));
        }
    }

    pub(super) async fn run_intern_command(&mut self, rest: &str) {
        if self.intern_tools.is_empty() {
            self.tui.state.push_system_message(
                "no interns configured. add `interns` to .stynx/settings.json, \
or set DEEPSEEK_API_KEY / OPENROUTER_API_KEY in .env and restart.",
            );
            return;
        }
        if rest.is_empty() {
            let names: Vec<String> = self.intern_tools.iter()
                .map(|t| t.label().to_string()).collect();
            self.tui.state.push_system_message(format!(
                "usage: /intern [<name>] <task description>\navailable interns: {}",
                names.join(", "),
            ));
            return;
        }

        let (intern, task) = split_intern_task(&self.intern_tools, rest);
        if task.is_empty() {
            self.tui.state.push_system_message("usage: /intern [<name>] <task description>");
            return;
        }
        self.run_intern_task(&intern, &task).await;
    }

    async fn run_intern_task(&mut self, intern: &InternTool, task: &str) {
        self.tui.state.push_system_message(format!(
            "🧑‍🎓 {label} intern working on: {task}",
            label = intern.label(),
        ));
        match intern.run_task(task).await {
            Ok(output) => {
                self.tui.state.push_system_message(format!(
                    "🧑‍🎓 {label} intern result:\n{output}",
                    label = intern.label(),
                ));
            }
            Err(e) => {
                self.tui.state.push_system_message(format!(
                    "{label} intern failed: {e}",
                    label = intern.label(),
                ));
            }
        }
    }
}

fn split_intern_task(intern_tools: &[Arc<InternTool>], rest: &str) -> (Arc<InternTool>, String) {
    match rest.split_once(' ') {
        Some((first, tail)) => {
            let first_t = first.trim();
            let pick = intern_tools.iter()
                .find(|t| t.label().eq_ignore_ascii_case(first_t))
                .cloned();
            match pick {
                Some(t) => (t, tail.trim().to_string()),
                None => (intern_tools[0].clone(), rest.to_string()),
            }
        }
        None => (intern_tools[0].clone(), rest.to_string()),
    }
}
