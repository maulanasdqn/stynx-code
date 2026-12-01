//! The integrated terminal: a tab strip of shells, each an alacritty
//! emulator on a PTY drawn by a custom GPUI element.

mod colors;
mod element;
mod keys;
mod mouse;
mod pty;
mod view;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, Focusable as _, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::application::terminal::manager::TerminalManager;
use crate::application::terminal::shells::default_shell;
use crate::ui::TooltipText as _;
use crate::ui::theme::{self, Palette};
use pty::Pty;
use view::{GridSize, TerminalEvent, TerminalView};

pub enum TerminalPanelEvent {
    /// The user hid the panel.
    Hide,
    /// The last terminal closed.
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
    manager: Rc<RefCell<TerminalManager>>,
    shell_name: SharedString,
    tabs: Vec<TerminalTab>,
    active: usize,
    last_number: usize,
    _quit: Subscription,
}

impl EventEmitter<TerminalPanelEvent> for TerminalPanel {}

impl TerminalPanel {
    pub fn new(cwd: Option<PathBuf>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shell = default_shell();
        let shell_name = shell.rsplit(['/', '\\']).next().unwrap_or(&shell).trim_end_matches(".exe").to_string();
        let quit = cx.on_app_quit(|this, _| {
            this.manager.borrow_mut().close_all();
            std::future::ready(())
        });
        Self {
            cwd,
            manager: Rc::default(),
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
        let (pty, output) = match Pty::spawn(&self.manager, &cwd, GridSize::default()) {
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
        self.manager.borrow_mut().close_all();
        self.tabs.clear();
        self.emptied(cx);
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
        self.manager.borrow_mut().close(id);
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.emptied(cx);
            return;
        }
        if index < self.active || self.active == self.tabs.len() {
            self.active -= 1;
        }
        self.activate(self.active, window, cx);
    }

    fn emptied(&mut self, cx: &mut Context<Self>) {
        self.active = 0;
        self.last_number = 0;
        cx.emit(TerminalPanelEvent::Empty);
        cx.notify();
    }

    fn render_tab(
        &self,
        tab: &TerminalTab,
        active: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let view = tab.view.read(cx);
        let id = tab.id;
        h_flex()
            .id(("terminal-tab", id))
            .flex_shrink_0()
            .gap(px(5.))
            .h(px(24.))
            .pl(px(9.))
            .pr(px(6.))
            .rounded_full()
            .text_xs()
            .whitespace_nowrap()
            .cursor_pointer()
            .text_color(if active { palette.label } else { palette.secondary })
            .when(active, |tab| tab.bg(palette.quaternary))
            .hover(move |style| style.bg(palette.hover))
            .when(view.exited(), |tab| tab.opacity(0.55))
            .when_some(view.title().map(str::to_string), |tab, title| tab.tooltip_text(title))
            .on_click(cx.listener(move |this, _, window, cx| this.select(id, window, cx)))
            .child(Icon::new(IconName::Terminal).with_size(px(11.)))
            .child(format!("{} {}", self.shell_name, tab.number))
            .child(
                div()
                    .id(("terminal-close", id))
                    .flex()
                    .p(px(3.))
                    .rounded_full()
                    .hover(move |style| style.bg(palette.hover))
                    .child(Icon::new(IconName::X).with_size(px(8.)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.close(id, window, cx);
                    })),
            )
    }
}

impl Drop for TerminalPanel {
    fn drop(&mut self) {
        self.manager.borrow_mut().close_all();
    }
}

impl Render for TerminalPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| self.render_tab(tab, index == self.active, palette, cx).into_any_element())
            .collect();
        let header = h_flex()
            .h(px(34.))
            .flex_shrink_0()
            .gap_2()
            .pl(px(14.))
            .pr_2()
            .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(palette.secondary).child("TERMINAL"))
            .child(h_flex().id("terminal-tabs").min_w_0().gap_1().overflow_x_scroll().children(tabs))
            .child(div().flex_1())
            .child(
                Button::new("terminal-new")
                    .ghost()
                    .small()
                    .icon(IconName::Plus)
                    .tooltip("New Terminal")
                    .on_click(cx.listener(|this, _, window, cx| this.open_new(window, cx))),
            )
            .child(
                Button::new("terminal-hide")
                    .ghost()
                    .small()
                    .icon(IconName::ChevronDown)
                    .tooltip("Hide Panel (⌘`)")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(TerminalPanelEvent::Hide))),
            );
        let active = self.tabs.get(self.active).map(|tab| tab.view.clone());
        v_flex().size_full().min_h_0().child(header).child(div().flex_1().min_h_0().children(active))
    }
}
