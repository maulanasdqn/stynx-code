#[cfg(feature = "dev-screenshot")]
mod dev_steps;
mod layout;

use futures::channel::mpsc;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div,
};

use crate::state::app_state::{AppState, ViewMode};
use crate::state::branch_watch::LocalBranches;
use crate::state::chat::ChatState;
use crate::state::remote::RemoteState;
use crate::ui::actions::*;
use crate::ui::chat::ChatView;
use crate::ui::files_panel::FilesPanel;
use crate::ui::ide::{IdeParts, IdeWorkspace};
use crate::ui::machine_terminal::MachineTerminal;
use crate::ui::sidebar::{SidebarParts, SidebarView};
use crate::ui::toolbar::ToolbarParts;
use crate::ui::{theme, toolbar};

pub struct StynxWindow {
    app: Entity<AppState>,
    chat: Entity<ChatState>,
    sidebar: Entity<SidebarView>,
    chat_view: Entity<ChatView>,
    remote: Entity<RemoteState>,
    terminal: Entity<MachineTerminal>,
    files: Entity<FilesPanel>,
    ide: Option<Entity<IdeWorkspace>>,
    _subscriptions: Vec<Subscription>,
}

fn apply_launch(app: &Entity<AppState>, launch: crate::LaunchOptions, cx: &mut Context<StynxWindow>) {
    app.update(cx, |app, cx| {
        if launch.code_mode {
            app.set_view_mode(ViewMode::Code, cx);
        }
        app.start(launch.workspace, cx);
    });
}

fn build_subscriptions(
    entities: (&Entity<AppState>, &Entity<RemoteState>, &Entity<MachineTerminal>),
    window: &mut Window,
    cx: &mut Context<StynxWindow>,
) -> Vec<Subscription> {
    let (app, remote, terminal) = entities;
    vec![
        cx.observe_in(app, window, |this, app, window, cx| {
            if app.read(cx).view_mode() == ViewMode::Code {
                this.ensure_ide(window, cx);
            }
            cx.notify();
        }),
        cx.observe_window_appearance(window, |_, window, cx| theme::apply(window, cx)),
        cx.observe(remote, |_, _, cx| cx.notify()),
        cx.observe(terminal, |_, _, cx| cx.notify()),
    ]
}

impl StynxWindow {
    pub fn new(launch: crate::LaunchOptions, window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::apply(window, cx);
        let (events_tx, events_rx) = mpsc::unbounded();
        let app = cx.new(|_| AppState::new(events_tx));
        let chat = cx.new(|cx| ChatState::new(app.clone(), events_rx, cx));
        let remote = cx.new(|cx| RemoteState::new(chat.clone(), cx));
        let branches = cx.new(|cx| LocalBranches::new(app.clone(), cx));
        let parts = SidebarParts { app: app.clone(), chat: chat.clone(), remote: remote.clone(), branches };
        let sidebar = cx.new(|cx| SidebarView::new(parts, window, cx));
        let chat_view = cx.new(|cx| ChatView::new(app.clone(), chat.clone(), window, cx));
        let files = cx.new(|cx| FilesPanel::new(app.clone(), chat.clone(), cx));
        let terminal = cx.new(|cx| MachineTerminal::new(&app, remote.clone(), window, cx));
        let subscriptions = build_subscriptions((&app, &remote, &terminal), window, cx);

        apply_launch(&app, launch, cx);

        let mut this = Self {
            app,
            chat,
            sidebar,
            chat_view,
            remote,
            terminal,
            files,
            ide: None,
            _subscriptions: subscriptions,
        };
        if this.app.read(cx).view_mode() == ViewMode::Code {
            this.ensure_ide(window, cx);
        }
        #[cfg(feature = "dev-screenshot")]
        crate::ui::dev_screenshot::start(cx.entity().downgrade(), window, cx);
        this
    }

    fn build_toolbar_parts(&self, cx: &App) -> ToolbarParts<'_> {
        let terminal = self.terminal.read(cx);
        let is_open = terminal.can_open(cx).then(|| terminal.is_chat_visible());
        ToolbarParts { app: &self.app, chat: &self.chat, terminal: is_open }
    }

    fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ide = self.ide.clone().filter(|_| self.app.read(cx).view_mode() == ViewMode::Code);
        match ide {
            Some(ide) => ide.update(cx, |ide, cx| ide.toggle_terminal(window, cx)),
            None => self.terminal.update(cx, |terminal, cx| terminal.toggle_chat(window, cx)),
        }
    }

    fn ensure_ide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ide.is_some() {
            return;
        }
        let parts = IdeParts {
            app: self.app.clone(),
            chat: self.chat.clone(),
            chat_view: self.chat_view.clone(),
            terminal: self.terminal.clone(),
            remote: self.remote.clone(),
        };
        let ide = cx.new(|cx| IdeWorkspace::new(parts, window, cx));
        self.ide = Some(ide);
    }

    fn render_welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app.clone();
        v_flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_3()
            .child(div().text_lg().text_color(cx.theme().muted_foreground).child("No workspace open"))
            .child(
                Button::new("open-workspace")
                    .primary()
                    .label("Open Workspace…")
                    .on_click(move |_, _, cx| app.update(cx, |app, cx| app.pick_workspace(cx))),
            )
    }
}

impl Render for StynxWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let body = self.render_body(cx);

        v_flex()
            .id("stynx-window")
            .key_context("Stynx")
            .size_full()
            .bg(palette.text_bg)
            .text_color(palette.label)
            .on_action(cx.listener(|this, _: &ToggleViewMode, _, cx| {
                this.app.update(cx, |app, cx| app.toggle_view_mode(cx));
            }))
            .on_action(cx.listener(|this, _: &NewSession, _, cx| {
                this.chat.update(cx, |chat, cx| chat.start_new_session(cx));
            }))
            .on_action(cx.listener(|this, _: &OpenWorkspace, _, cx| {
                this.app.update(cx, |app, cx| app.pick_workspace(cx));
            }))
            .on_action(cx.listener(|this, _: &ToggleTerminal, window, cx| this.toggle_terminal(window, cx)))
            .child(toolbar::render(self.build_toolbar_parts(cx), cx))
            .child(self.render_content_row(body, cx))
    }
}
