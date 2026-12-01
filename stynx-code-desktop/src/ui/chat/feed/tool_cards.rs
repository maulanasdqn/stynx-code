use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
    px,
};

use crate::state::chat::ToolCard;
use crate::ui::theme::Palette;

use super::ToggleRow;

fn get_tool_glyph(name: &str) -> (IconName, bool) {
    match name {
        "file_write" => (IconName::FilePlus, true),
        "file_edit" => (IconName::Pencil, true),
        "read" => (IconName::FileText, false),
        "bash" => (IconName::SquareTerminal, false),
        "glob" => (IconName::Search, false),
        "grep" => (IconName::FileSearch, false),
        "web_fetch" | "web_search" => (IconName::Globe, false),
        "todo_write" | "todo_read" => (IconName::ListChecks, false),
        _ if name.starts_with("delegate_to_") => (IconName::Users, true),
        _ => (IconName::Settings, false),
    }
}

pub(super) fn render_action_card(
    id: u64,
    tool: &ToolCard,
    expanded: bool,
    toggle: ToggleRow,
    palette: Palette,
    cx: &App,
) -> AnyElement {
    let (glyph, accent) = get_tool_glyph(&tool.name);
    let has_detail = !tool.detail.trim().is_empty();
    let mono = cx.theme().mono_font_family.clone();
    let status = if tool.running {
        Spinner::new().xsmall().color(palette.secondary).into_any_element()
    } else if tool.is_error {
        Icon::new(IconName::TriangleAlert).xsmall().text_color(palette.orange).into_any_element()
    } else if let Some(badge) = tool.badge {
        div()
            .px_1p5()
            .rounded(px(4.))
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .bg(if badge == 'A' { palette.green.opacity(0.18) } else { palette.orange.opacity(0.18) })
            .text_color(if badge == 'A' { palette.green } else { palette.orange })
            .child(badge.to_string())
            .into_any_element()
    } else {
        Icon::new(IconName::Check).xsmall().text_color(palette.green).into_any_element()
    };

    v_flex()
        .gap_1()
        .child(
            h_flex()
                .id(SharedString::from(format!("tool-{id}")))
                .gap_2()
                .px_3()
                .py_1p5()
                .rounded(px(10.))
                .bg(if accent { palette.accent_soft } else { palette.hover })
                .when(has_detail, |card| {
                    card.cursor_pointer().on_click(move |_, _, cx| toggle(id, cx))
                })
                .child(
                    Icon::new(glyph)
                        .small()
                        .text_color(if accent { palette.accent } else { palette.secondary }),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_family(mono.clone())
                                .truncate()
                                .child(if tool.title.is_empty() { tool.name.clone() } else { tool.title.clone() }),
                        )
                        .child(div().flex_shrink_0().text_xs().text_color(palette.tertiary).child(tool.name.clone())),
                )
                .when_some(tool.stat.clone(), |card, stat| {
                    card.child(div().text_xs().text_color(palette.green).child(stat))
                })
                .child(status),
        )
        .when(expanded && has_detail, |column| {
            column.child(
                div()
                    .id(SharedString::from(format!("tool-detail-{id}")))
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .px_3()
                    .py_2()
                    .rounded(px(10.))
                    .bg(palette.panel)
                    .border_1()
                    .border_color(palette.separator)
                    .text_xs()
                    .font_family(mono)
                    .text_color(palette.secondary)
                    .child(tool.detail.clone()),
            )
        })
        .into_any_element()
}

pub(super) fn render_cross_workspace(tool: &ToolCard, incoming: bool, palette: Palette) -> AnyElement {
    let chip = |text: String| {
        div().px_2().py_0p5().rounded_full().bg(palette.hover).text_xs().child(text)
    };
    let status = if tool.running {
        h_flex()
            .gap_1()
            .text_xs()
            .text_color(palette.secondary)
            .child(Spinner::new().xsmall())
            .child(if incoming { "working…" } else { "waiting…" })
            .into_any_element()
    } else if tool.is_error {
        Icon::new(IconName::TriangleAlert).xsmall().text_color(palette.orange).into_any_element()
    } else {
        Icon::new(IconName::CircleCheck).xsmall().text_color(palette.green).into_any_element()
    };
    v_flex()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(px(12.))
        .bg(palette.panel)
        .border_1()
        .border_color(palette.panel_edge)
        .child(
            h_flex()
                .gap_2()
                .child(
                    Icon::new(if incoming { IconName::Inbox } else { IconName::Send })
                        .xsmall()
                        .text_color(palette.accent),
                )
                .map(|row| {
                    if incoming {
                        row.child(div().text_sm().child("Incoming from another workspace"))
                    } else {
                        row.child(chip("this workspace".into()))
                            .child(Icon::new(IconName::ArrowRight).xsmall().text_color(palette.secondary))
                            .child(chip(if tool.title.is_empty() { "workspace".into() } else { tool.title.clone() }))
                    }
                })
                .child(div().flex_1())
                .child(status),
        )
        .when_some(tool.subtitle.clone(), |card, task| card.child(div().text_sm().child(task)))
        .when(!incoming && !tool.running && !tool.detail.is_empty(), |card| {
            let reply: String = tool.detail.chars().take(400).collect();
            card.child(div().text_sm().text_color(palette.secondary).child(format!("↩ {reply}")))
        })
        .into_any_element()
}
