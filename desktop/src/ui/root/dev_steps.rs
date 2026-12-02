use gpui_kit::{App, Context, Window};

use super::StynxWindow;
use crate::ui::providers::OpenRequest;
use crate::ui::theme;

impl StynxWindow {
    pub fn run_dev_step(&mut self, step: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mode) = crate::ui::dev_screenshot::parse_view_mode(step) {
            self.app.update(cx, |app, cx| app.set_view_mode(mode, cx));
            return;
        }
        if let Some(choice) = crate::ui::dev_screenshot::parse_choice(step) {
            self.chat.update(cx, |chat, cx| chat.respond_permission(choice, cx));
            return;
        }
        if step == "light" || step == "dark" {
            theme::set_appearance(step == "dark", window, cx);
            return;
        }
        if let Some(selected) = step.strip_prefix("providers") {
            let selected = selected.strip_prefix(':').map(str::to_string);
            crate::ui::providers::open(OpenRequest { app: self.app.clone(), selected }, window, cx);
            return;
        }
        if self.run_remote_step(step, window, cx) {
            return;
        }
        if step == "sidebar" {
            self.app.update(cx, |app, cx| app.set_show_sidebar(true, cx));
            return;
        }
        if let Some(text) = step.strip_prefix("send:") {
            let text = text.to_string();
            self.chat.update(cx, |chat, cx| chat.send(text, Vec::new(), None, cx));
            return;
        }
        if let Some(ide) = &self.ide {
            ide.update(cx, |ide, cx| ide.run_dev_step(step, window, cx));
        }
    }

    fn run_remote_step(&mut self, step: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(machine) = step.strip_prefix("machine:") {
            let choice = crate::ui::dev_screenshot::parse_machine(machine);
            self.remote.update(cx, |remote, cx| remote.select_machine(choice, cx));
        } else if step == "terminal" {
            self.toggle_terminal(window, cx);
        } else if let Some(name) = step.strip_prefix("dump:") {
            self.save_terminal_dump(name, cx);
        } else if let Some(name) = step.strip_prefix("status:") {
            self.save_status_dump(name, cx);
        } else if let Some(text) = step.strip_prefix("term:") {
            self.terminal.read(cx).send_text(&format!("{text}\n"), cx);
        } else {
            return false;
        }
        true
    }

    fn save_status_dump(&self, name: &str, cx: &App) {
        let Ok(dir) = std::env::var("STYNX_SCREENSHOT_DIR") else { return };
        let _ = std::fs::write(format!("{dir}/{name}.txt"), self.sidebar.read(cx).build_dev_status(cx));
    }

    fn save_terminal_dump(&self, name: &str, cx: &App) {
        let Ok(dir) = std::env::var("STYNX_SCREENSHOT_DIR") else { return };
        let terminal = self.terminal.read(cx);
        let mode = self.app.read(cx).view_mode();
        let machine = self.remote.read(cx).selected().remote_name().unwrap_or("this computer").to_string();
        let header = format!("mode={mode:?} machine={machine} chat_visible={}\n", terminal.is_chat_visible());
        let text = header + &terminal.read_screen_text(cx);
        let _ = std::fs::write(format!("{dir}/{name}.txt"), text);
    }
}
