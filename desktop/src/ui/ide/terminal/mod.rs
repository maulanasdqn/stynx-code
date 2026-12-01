mod colors;
mod element;
mod keys;
mod mouse;
mod pty;
mod tab_bar;
mod view;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, Focusable as _, SharedString, Subscription, Window,
};

use crate::application::terminal::manager::TerminalRegistry;
use crate::application::terminal::shells::detect_shell;
use pty::Pty;
use view::{GridSize, TerminalEvent, TerminalView};

pub enum TerminalPanelEvent {
    Hide,
    Empty,
}

struct TerminalTab {
    id: u32,
    number: usize,
    view: Entity<TerminalView>,
    _subscription: Subscription,
}

pub struct TerminalPanel {
    cwd: Option<PathBuf>,
    registry: Rc<RefCell<TerminalRegistry>>,
    shell_name: SharedString,
    tabs: Vec<TerminalTab>,
    active: usize,
    last_number: usize,
    _quit: Subscription,
}

impl EventEmitter<TerminalPanelEvent> for TerminalPanel {}

impl TerminalPanel {
    pub fn new(cwd: Option<PathBuf>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shell = detect_shell();
        let shell_name = shell.rsplit(['/', '\\']).next().unwrap_or(&shell).trim_end_matches(".exe").to_string();
        let quit = cx.on_app_quit(|this, _| {
            this.registry.borrow_mut().close_all();
            std::future::ready(())
        });
        Self {
            cwd,
            registry: Rc::default(),
            shell_name: shell_name.into(),
            tabs: Vec::new(),
            active: 0,
            last_number: 0,
            _quit: quit,
        }
    }

    pub fn set_cwd(&mut self, cwd: Option<PathBuf>, _cx: &mut Context<Self>) {
        self.cwd = cwd;
    }

    pub fn has_terminals(&self) -> bool {
        !self.tabs.is_empty()
    }

    pub fn open_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cwd = self.cwd.clone().or_else(std::env::home_dir).unwrap_or_else(|| PathBuf::from("/"));
        let (pty, output) = match Pty::spawn(&self.registry, &cwd, GridSize::default()) {
            Ok(spawned) => spawned,
            Err(error) => {
                window.push_notification(Notification::error(format!("Could not start a terminal: {error}")), cx);
                return;
            }
        };
        let id = pty.id();
        let view = cx.new(|cx| TerminalView::new(pty, output, window, cx));
        let subscription = cx.subscribe(&view, |_, _, event: &TerminalEvent, cx| match event {
            TerminalEvent::TitleChanged | TerminalEvent::Exited => cx.notify(),
        });
        self.last_number += 1;
        self.tabs.push(TerminalTab { id, number: self.last_number, view, _subscription: subscription });
        self.activate(self.tabs.len() - 1, window, cx);
    }

    pub fn close_all(&mut self, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            return;
        }
        self.registry.borrow_mut().close_all();
        self.tabs.clear();
        self.on_emptied(cx);
    }

    pub fn focus_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get(self.active) {
            tab.view.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.active = index;
        self.focus_active(window, cx);
        cx.notify();
    }

    fn select(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
            self.activate(index, window, cx);
        }
    }

    fn close(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else { return };
        self.registry.borrow_mut().close(id);
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.on_emptied(cx);
            return;
        }
        if index < self.active || self.active == self.tabs.len() {
            self.active -= 1;
        }
        self.activate(self.active, window, cx);
    }

    fn on_emptied(&mut self, cx: &mut Context<Self>) {
        self.active = 0;
        self.last_number = 0;
        cx.emit(TerminalPanelEvent::Empty);
        cx.notify();
    }
}

impl Drop for TerminalPanel {
    fn drop(&mut self) {
        self.registry.borrow_mut().close_all();
    }
}
