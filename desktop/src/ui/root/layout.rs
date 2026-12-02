use gpui_kit::component::resizable::{resizable_panel, v_resizable};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, IntoElement, ParentElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::Button;

use crate::state::app_state::{AppState, ViewMode};
use crate::ui::theme::{self, Palette};
use crate::ui::providers::OpenRequest;
use crate::state::remote::MachineChoice;
use crate::ui::machine_view;

use super::StynxWindow;

impl StynxWindow {
    fn render_chat_column(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = *theme::get_palette(cx);
        let remote = self.remote.read(cx);
        if let MachineChoice::Remote(machine) = remote.selected()
            && self.chat.read(cx).remote().is_none()
        {
            let placeholder = machine_view::render_placeholder(machine, remote.find_link_state(machine), palette);
            return v_flex().flex_1().min_w(px(400.)).min_h_0().child(placeholder).into_any_element();
        }
        let chat = div().flex_1().min_h_0().flex().child(self.chat_view.clone());
        let terminal = self.terminal.read(cx);
        let is_terminal_visible = terminal.can_open(cx) && terminal.is_chat_visible();
        let column = v_flex().flex_1().min_w(px(400.)).min_h_0();
        if !is_terminal_visible {
            return column.child(chat).into_any_element();
        }
        let panel = div().size_full().px_2().pb_2().child(render_terminal_card(palette).child(self.terminal.clone()));
        column
            .child(
                v_resizable("remote-chat")
                    .child(resizable_panel().child(chat))
                    .child(resizable_panel().size(px(TERMINAL_HEIGHT)).size_range(px(TERMINAL_MIN)..px(TERMINAL_MAX)).child(panel)),
            )
            .into_any_element()
    }

    pub(super) fn render_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let app = self.app.read(cx);
        let mode = app.view_mode();
        let show_files = app.show_files();
        let needs_workspace = app.needs_workspace();

        if needs_workspace {
            self.render_welcome(cx).into_any_element()
        } else if mode == ViewMode::Code
            && let Some(ide) = &self.ide
        {
            ide.clone().into_any_element()
        } else {
            h_flex()
                .flex_1()
                .min_h_0()
                .items_stretch()
                .child(self.render_chat_column(cx))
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
        }
    }

    pub(super) fn render_content_row(&self, body: AnyElement, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let app = self.app.read(cx);
        let show_sidebar = app.show_sidebar();
        let boot_error = app.boot_error().map(str::to_string);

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
                        column.child(render_boot_error(error, self.app.clone(), palette, cx))
                    })
                    .child(body),
            )
    }
}

const TERMINAL_HEIGHT: f32 = 260.;
const TERMINAL_MIN: f32 = 120.;
const TERMINAL_MAX: f32 = 640.;

fn render_terminal_card(palette: Palette) -> gpui_kit::Div {
    v_flex()
        .size_full()
        .rounded(px(14.))
        .bg(palette.panel)
        .border_1()
        .border_color(palette.panel_edge)
        .overflow_hidden()
}

fn render_boot_error(error: String, app: gpui_kit::Entity<AppState>, palette: Palette, cx: &App) -> impl IntoElement {
    h_flex()
        .gap_3()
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
        .child(div().flex_1().min_w_0().child(format!("Could not start the engine: {error}")))
        .child(
            Button::new("boot-providers")
                .small()
                .icon(IconName::Plug)
                .label("Connect a provider")
                .on_click(move |_, window, cx| crate::ui::providers::open(OpenRequest { app: app.clone(), selected: None }, window, cx)),
        )
}
