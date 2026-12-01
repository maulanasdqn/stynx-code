use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::{
    App, Entity, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use crate::state::ide::{IdeState, SidePanel};
use crate::ui::TooltipText as _;
use crate::ui::theme::{self, Palette};

pub fn render(ide: &Entity<IdeState>, cx: &mut App) -> impl IntoElement {
    let palette = *theme::get_palette(cx);
    let state = ide.read(cx);
    let errors = state.error_count();
    let warnings = state.warning_count();
    let message = state.message().clone();
    let servers = list_servers(state);
    let open_problems = ide.clone();

    h_flex()
        .h(px(26.))
        .flex_shrink_0()
        .gap_3()
        .px_3()
        .border_t_1()
        .border_color(palette.separator)
        .bg(palette.panel)
        .text_xs()
        .text_color(palette.secondary)
        .child(
            h_flex()
                .id("status-problems")
                .gap_2()
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    open_problems.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Problems, cx))
                })
                .child(render_count(IconName::CircleX, errors, if errors > 0 { palette.red } else { palette.tertiary }))
                .child(render_count(IconName::TriangleAlert, warnings, if warnings > 0 { palette.orange } else { palette.tertiary })),
        )
        .when(!message.is_empty(), |bar| bar.child(render_message(message)))
        .child(div().flex_1())
        .children(servers.into_iter().map(|server| render_server(server, palette)))
}

fn list_servers(state: &IdeState) -> Vec<(String, String, String)> {
    state
        .lsp_status()
        .iter()
        .map(|(name, status)| (name.clone(), status.state.clone(), status.message.clone()))
        .collect()
}

fn render_count(icon: IconName, count: usize, color: Hsla) -> impl IntoElement {
    h_flex()
        .gap_1()
        .child(Icon::new(icon).xsmall().text_color(color))
        .child(count.to_string())
}

fn render_message(message: SharedString) -> impl IntoElement {
    div()
        .id("status-message")
        .min_w_0()
        .truncate()
        .with_tooltip(message.clone())
        .child(message)
}

fn render_server((name, state, message): (String, String, String), palette: Palette) -> impl IntoElement {
    let busy = matches!(state.as_str(), "busy" | "starting");
    let color = match state.as_str() {
        "ready" => palette.green,
        "error" | "missing" => palette.red,
        _ => palette.orange,
    };
    h_flex()
        .id(SharedString::from(format!("lsp-{name}")))
        .gap_1()
        .max_w(px(220.))
        .with_tooltip(message.clone())
        .map(|row| {
            if busy {
                row.child(Spinner::new().xsmall())
            } else {
                row.child(div().size(px(6.)).rounded_full().bg(color))
            }
        })
        .child(div().truncate().child(if state == "busy" { message } else { name }))
}
