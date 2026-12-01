use futures::channel::mpsc;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::state::app_state::{AppState, ViewMode};
use crate::state::chat::ChatState;
use crate::ui::actions::*;
use crate::ui::chat::ChatView;
use crate::ui::files_panel::FilesPanel;
use crate::ui::ide::IdeWorkspace;
use crate::ui::sidebar::SidebarView;
use crate::ui::{theme, toolbar};

/// The single Stynx window: toolbar, sidebar, and either the Chat layout
/// (transcript plus the files-changed panel) or the Code-mode IDE.
pub struct StynxWindow {
    app: Entity<AppState>,
    chat: Entity<ChatState>,
    sidebar: Entity<SidebarView>,
    chat_view: Entity<ChatView>,
    files: Entity<FilesPanel>,
    ide: Option<Entity<IdeWorkspace>>,
    _subscriptions: Vec<Subscription>,
}

impl StynxWindow {
    pub fn new(launch: crate::LaunchOptions, window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::apply(window, cx);
        let (events_tx, events_rx) = mpsc::unbounded();
        let app = cx.new(|_| AppState::new(events_tx));
        let chat = cx.new(|cx| ChatState::new(app.clone(), events_rx, cx));
        let sidebar = cx.new(|cx| SidebarView::new(app.clone(), chat.clone(), window, cx));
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
        ];

        app.update(cx, |app, cx| {
            if launch.code_mode {
                app.set_view_mode(ViewMode::Code, cx);
            }
            app.boot(launch.workspace, cx);
        });

        let mut this = Self {
            app,
            chat,
            sidebar,
            chat_view,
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

    /// One scripted step of the `dev-screenshot` walkthrough.
    #[cfg(feature = "dev-screenshot")]
    pub fn dev_step(&mut self, step: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mode) = crate::ui::dev_screenshot::view_mode_for(step) {
            self.app.update(cx, |app, cx| app.set_view_mode(mode, cx));
            return;
        }
        if step == "deny" {
            self.chat.update(cx, |chat, cx| chat.respond_permission(stynx_code_permission::PromptChoice::Deny, cx));
            return;
        }
        if step == "light" || step == "dark" {
            theme::force(step == "dark", window, cx);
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
            ide.update(cx, |ide, cx| ide.dev_step(step, window, cx));
        }
    }

    /// The IDE is built the first time Code mode opens, so Chat stays light.
    fn ensure_ide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ide.is_some() {
            return;
        }
        let ide = cx.new(|cx| {
            IdeWorkspace::new(self.app.clone(), self.chat.clone(), self.chat_view.clone(), window, cx)
        });
        self.ide = Some(ide);
    }

    fn welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .on_click(move |_, _, cx| app.update(cx, |app, cx| app.choose_workspace(cx))),
            )
    }
}

impl Render for StynxWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let app = self.app.read(cx);
        let mode = app.view_mode();
        let show_sidebar = app.show_sidebar();
        let show_files = app.show_files();
        let needs_workspace = app.needs_workspace();
        let boot_error = app.boot_error().map(str::to_string);

        let body = if needs_workspace {
            self.welcome(cx).into_any_element()
        } else if mode == ViewMode::Code
            && let Some(ide) = &self.ide
        {
            ide.clone().into_any_element()
        } else {
            h_flex()
                .flex_1()
                .min_h_0()
                .items_stretch()
                .child(div().flex_1().min_w(px(400.)).flex().child(self.chat_view.clone()))
                .when(show_files, |row| {
                    row.child(
                        div()
                            .w(gpui_kit::relative(0.42))
                            .min_w(px(360.))
                            .flex()
                            .pr_2()
                            .pb_2()
                            .child(self.files.clone()),
                    )
                })
                .into_any_element()
        };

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
                this.app.update(cx, |app, cx| app.choose_workspace(cx));
            }))
            .child(toolbar::render(&self.app, &self.chat, window, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .when(show_sidebar, |row| {
                        row.child(div().w(px(272.)).flex_shrink_0().flex().pl_2().pb_2().child(self.sidebar.clone()))
                    })
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .when_some(boot_error, |column, error| {
                                column.child(
                                    div()
                                        .mx_4()
                                        .mb_2()
                                        .px_3()
                                        .py_2()
                                        .rounded(cx.theme().radius)
                                        .bg(palette.red.opacity(0.12))
                                        .border_1()
                                        .border_color(palette.red.opacity(0.4))
                                        .text_color(palette.red)
                                        .text_sm()
                                        .child(format!("Could not start the engine: {error}")),
                                )
                            })
                            .child(body),
                    ),
            )
    }
}
