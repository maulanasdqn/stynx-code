mod layout;

use futures::channel::mpsc;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div,
};

use crate::state::app_state::{AppState, ViewMode};
use crate::state::chat::ChatState;
use crate::state::remote::RemoteState;
use crate::ui::actions::*;
use crate::ui::chat::ChatView;
use crate::ui::files_panel::FilesPanel;
use crate::ui::ide::IdeWorkspace;
use crate::ui::sidebar::{SidebarParts, SidebarView};
use crate::ui::{theme, toolbar};
#[cfg(feature = "dev-screenshot")]
use crate::ui::providers::OpenRequest;

pub struct StynxWindow {
    app: Entity<AppState>,
    chat: Entity<ChatState>,
    sidebar: Entity<SidebarView>,
    chat_view: Entity<ChatView>,
    remote: Entity<RemoteState>,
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

impl StynxWindow {
    pub fn new(launch: crate::LaunchOptions, window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::apply(window, cx);
        let (events_tx, events_rx) = mpsc::unbounded();
        let app = cx.new(|_| AppState::new(events_tx));
        let chat = cx.new(|cx| ChatState::new(app.clone(), events_rx, cx));
        let remote = cx.new(|cx| RemoteState::new(chat.clone(), cx));
        let parts = SidebarParts { app: app.clone(), chat: chat.clone(), remote: remote.clone() };
        let sidebar = cx.new(|cx| SidebarView::new(parts, window, cx));
        let chat_view = cx.new(|cx| ChatView::new(app.clone(), chat.clone(), window, cx));
        let files = cx.new(|cx| FilesPanel::new(app.clone(), chat.clone(), cx));

        let subscriptions = vec![
            cx.observe_in(&app, window, |this, app, window, cx| {
                if app.read(cx).view_mode() == ViewMode::Code {
                    this.ensure_ide(window, cx);
                }
                cx.notify();
            }),
            cx.observe_window_appearance(window, |_, window, cx| theme::apply(window, cx)),
            cx.observe(&remote, |_, _, cx| cx.notify()),
        ];

        apply_launch(&app, launch, cx);

        let mut this = Self {
            app,
            chat,
            sidebar,
            chat_view,
            remote,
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

    #[cfg(feature = "dev-screenshot")]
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
        if let Some(machine) = step.strip_prefix("machine:") {
            let choice = crate::ui::dev_screenshot::parse_machine(machine);
            self.remote.update(cx, |remote, cx| remote.select_machine(choice, cx));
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

    fn ensure_ide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ide.is_some() {
            return;
        }
        let ide = cx.new(|cx| {
            IdeWorkspace::new(self.app.clone(), self.chat.clone(), self.chat_view.clone(), window, cx)
        });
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child(toolbar::render(&self.app, &self.chat, window, cx))
            .child(self.render_content_row(body, cx))
    }
}
