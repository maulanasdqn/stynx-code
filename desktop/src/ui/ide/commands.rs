use gpui_kit::{Context, Window};

use super::IdeWorkspace;
#[cfg(feature = "dev-screenshot")]
use crate::state::ide::SidePanel;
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
            _ => {}
        }
    }

    pub(super) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visible = self.ide.read(cx).terminal_visible();
        if visible {
            self.ide.update(cx, |ide, cx| ide.set_terminal_visible(false, cx));
            return;
        }
        if !self.terminal.read(cx).has_terminals() {
            self.terminal.update(cx, |terminal, cx| terminal.open_new(window, cx));
        }
        self.ide.update(cx, |ide, cx| ide.set_terminal_visible(true, cx));
        self.terminal.update(cx, |terminal, cx| terminal.focus_active(window, cx));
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
