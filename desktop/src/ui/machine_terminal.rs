use std::path::PathBuf;

use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, IntoElement, Render, Subscription, Window,
};

use crate::state::app_state::{AppEvent, AppState};
use crate::state::remote::{MachineChoice, RemoteState};
use crate::ui::ide::terminal::{TerminalPanel, TerminalPanelEvent};
use crate::ui::remote_terminal::RemoteTerminalPanel;

pub struct MachineTerminal {
    remote: Entity<RemoteState>,
    local: Entity<TerminalPanel>,
    remote_panel: Entity<RemoteTerminalPanel>,
    is_chat_visible: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TerminalPanelEvent> for MachineTerminal {}

impl MachineTerminal {
    pub fn new(app: &Entity<AppState>, remote: Entity<RemoteState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cwd = app.read(cx).workspace_path().map(PathBuf::from);
        let local = cx.new(|cx| TerminalPanel::new(cwd, window, cx));
        let remote_panel = cx.new(|cx| RemoteTerminalPanel::new(remote.clone(), window, cx));
        let subscriptions = vec![
            cx.subscribe(&local, |this, _, event, cx| this.apply_panel_event(event, cx)),
            cx.subscribe(&remote_panel, |this, _, event, cx| this.apply_panel_event(event, cx)),
            cx.subscribe(app, |this, app, event, cx| this.apply_app_event(&app, event, cx)),
            cx.observe(&remote, |_, _, cx| cx.notify()),
        ];
        Self { remote, local, remote_panel, is_chat_visible: false, _subscriptions: subscriptions }
    }

    fn apply_app_event(&mut self, app: &Entity<AppState>, event: &AppEvent, cx: &mut Context<Self>) {
        let AppEvent::SessionStarted { workspace_changed } = event;
        let cwd = app.read(cx).workspace_path().map(PathBuf::from);
        let is_changed = *workspace_changed;
        self.local.update(cx, |local, cx| {
            if is_changed {
                local.close_all(cx);
            }
            local.set_cwd(cwd, cx);
        });
    }

    pub fn is_chat_visible(&self) -> bool {
        self.is_chat_visible
    }

    pub fn can_open(&self, cx: &App) -> bool {
        match self.remote.read(cx).selected() {
            MachineChoice::Local => true,
            MachineChoice::Remote(_) => self.remote_panel.read(cx).can_open(cx),
        }
    }

    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.remote.read(cx).selected() {
            MachineChoice::Local => self.local.update(cx, |local, cx| local.show(window, cx)),
            MachineChoice::Remote(_) => self.remote_panel.update(cx, |panel, cx| panel.show(window, cx)),
        }
    }

    pub fn toggle_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_chat_visible {
            self.is_chat_visible = false;
        } else if self.can_open(cx) {
            self.is_chat_visible = true;
            self.show(window, cx);
        }
        cx.notify();
    }

    fn apply_panel_event(&mut self, event: &TerminalPanelEvent, cx: &mut Context<Self>) {
        self.is_chat_visible = false;
        cx.emit(*event);
        cx.notify();
    }

    #[cfg(feature = "dev-screenshot")]
    pub fn read_screen_text(&self, cx: &App) -> String {
        let view = match self.remote.read(cx).selected() {
            MachineChoice::Local => self.local.read(cx).find_active_view(),
            MachineChoice::Remote(_) => self.remote_panel.read(cx).find_active_view(cx),
        };
        view.map(|view| view.read(cx).read_screen_text()).unwrap_or_default()
    }

    #[cfg(feature = "dev-screenshot")]
    pub fn send_text(&self, text: &str, cx: &App) {
        match self.remote.read(cx).selected() {
            MachineChoice::Local => self.local.read(cx).send_text(text),
            MachineChoice::Remote(_) => self.remote_panel.read(cx).send_text(text, cx),
        }
    }
}

impl Render for MachineTerminal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.remote.read(cx).selected() {
            MachineChoice::Local => self.local.clone().into_any_element(),
            MachineChoice::Remote(_) => self.remote_panel.clone().into_any_element(),
        }
    }
}
