use gpui_kit::{Context, Window};

use super::IdeWorkspace;
#[cfg(feature = "dev-screenshot")]
use crate::state::ide::SidePanel;
#[cfg(feature = "dev-screenshot")]
use stynx_remote::git::GitAction;
use crate::ui::dialogs::confirm_destructive;

impl IdeWorkspace {
    #[cfg(feature = "dev-screenshot")]
    pub fn run_dev_step(&mut self, step: &str, window: &mut Window, cx: &mut Context<Self>) {
        match step {
            "quick" => self.ide.update(cx, |ide, cx| ide.set_quick_open(true, cx)),
            "noquick" => self.ide.update(cx, |ide, cx| ide.set_quick_open(false, cx)),
            "search" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Search, cx)),
            "git" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Git, cx)),
            "problems" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Problems, cx)),
            "interns" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Interns, cx)),
            "extensions" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Extensions, cx)),
            "explorer" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Explorer, cx)),
            "terminal" => self.toggle_terminal(window, cx),
            step if step.starts_with("open:") => {
                let path = step.trim_start_matches("open:").replace('|', "/");
                self.ide.update(cx, |ide, cx| ide.open_file(path, window, cx));
            }
            step if step.starts_with("diff:") => {
                let path = step.trim_start_matches("diff:").replace('|', "/");
                self.ide.update(cx, |ide, cx| ide.open_diff(path, false, cx));
            }
            "save" => self.ide.update(cx, |ide, cx| ide.save_active(cx)),
            step => self.run_dev_edit_step(step, window, cx),
        }
    }

    #[cfg(feature = "dev-screenshot")]
    fn run_dev_edit_step(&mut self, step: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = step.strip_prefix("type:") {
            self.ide.update(cx, |ide, cx| ide.insert_dev_text(&text.replace('|', "\n"), window, cx));
        } else if let Some(path) = step.strip_prefix("stage:") {
            let paths = vec![path.replace('|', "/")];
            self.ide.update(cx, |ide, cx| ide.run_git_action(GitAction::Stage { paths }, cx));
        } else if let Some(message) = step.strip_prefix("commit:") {
            let action = GitAction::Commit { message: message.to_string() };
            self.ide.update(cx, |ide, cx| ide.run_git_action(action, cx));
        } else if let Some(name) = step.strip_prefix("ide-dump:")
            && let Ok(dir) = std::env::var("STYNX_SCREENSHOT_DIR")
        {
            let _ = std::fs::write(format!("{dir}/{name}.txt"), self.ide.read(cx).build_dev_summary(cx));
        }
    }

    pub fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visible = self.ide.read(cx).terminal_visible();
        if visible {
            self.ide.update(cx, |ide, cx| ide.set_terminal_visible(false, cx));
            return;
        }
        self.ide.update(cx, |ide, cx| ide.set_terminal_visible(true, cx));
        self.terminal.update(cx, |terminal, cx| terminal.show(window, cx));
    }

    pub(super) fn close_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.ide.read(cx).active_key().map(str::to_string) else { return };
        if self.ide.update(cx, |ide, cx| ide.close_tab(&key, cx)) {
            return;
        }
        let ide = self.ide.clone();
        let name = crate::state::ide::extract_name(&key).to_string();
        confirm_destructive(
            window,
            cx,
            &format!("Close \"{name}\"?"),
            "Your unsaved changes will be lost.",
            "Discard",
            move |cx| ide.update(cx, |ide, cx| ide.remove_tab(&key, cx)),
        );
    }
}
