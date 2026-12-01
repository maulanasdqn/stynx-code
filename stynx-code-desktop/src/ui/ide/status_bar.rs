use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::{
    App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use crate::state::ide::{IdeState, SidePanel};
use crate::ui::TooltipText as _;
use crate::ui::theme;

/// Error/warning counts, the latest IDE message, and language-server states.
pub fn render(ide: &Entity<IdeState>, cx: &mut App) -> impl IntoElement {
    let palette = *theme::palette(cx);
    let state = ide.read(cx);
    let errors = state.error_count();
    let warnings = state.warning_count();
    let message = state.message().clone();
    let servers: Vec<(String, String, String)> = state
        .lsp_status()
        .iter()
        .map(|(name, status)| (name.clone(), status.state.clone(), status.message.clone()))
        .collect();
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
                .child(
                    h_flex()
                        .gap_1()
                        .child(Icon::new(IconName::CircleX).xsmall().text_color(if errors > 0 { palette.red } else { palette.tertiary }))
                        .child(errors.to_string()),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .child(Icon::new(IconName::TriangleAlert).xsmall().text_color(if warnings > 0 { palette.orange } else { palette.tertiary }))
                        .child(warnings.to_string()),
                ),
        )
        .when(!message.is_empty(), |bar| {
            bar.child(
                div()
                    .id("status-message")
                    .min_w_0()
                    .truncate()
                    .tooltip_text(message.clone())
                    .child(message),
            )
        })
        .child(div().flex_1())
        .children(servers.into_iter().map(|(name, state, message)| {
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
                .tooltip_text(message.clone())
                .map(|row| {
                    if busy {
                        row.child(Spinner::new().xsmall())
                    } else {
                        row.child(div().size(px(6.)).rounded_full().bg(color))
                    }
                })
                .child(div().truncate().child(if state == "busy" { message } else { name }))
        }))
}
