use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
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

struct ToolView<'a> {
    id: u64,
    tool: &'a ToolCard,
    mono: SharedString,
    palette: Palette,
}

pub(super) fn render_action_card(
    id: u64,
    tool: &ToolCard,
    expanded: bool,
    toggle: ToggleRow,
    palette: Palette,
    cx: &App,
) -> AnyElement {
    let has_detail = !tool.detail.trim().is_empty();
    let view = ToolView { id, tool, mono: cx.theme().mono_font_family.clone(), palette };
    v_flex()
        .gap_1()
        .child(render_tool_header(&view, toggle, has_detail))
        .when(expanded && has_detail, |column| column.child(render_tool_detail(&view)))
        .into_any_element()
}

fn render_tool_header(view: &ToolView, toggle: ToggleRow, has_detail: bool) -> impl IntoElement {
    let id = view.id;
    let palette = view.palette;
    let (glyph, accent) = get_tool_glyph(&view.tool.name);
    let status = render_tool_status(view.tool, palette);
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
        .child(render_tool_title(view))
        .when_some(view.tool.stat.clone(), |card, stat| {
            card.child(div().text_xs().text_color(palette.green).child(stat))
        })
        .child(status)
}

fn render_tool_title(view: &ToolView) -> impl IntoElement {
    let tool = view.tool;
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_family(view.mono.clone())
                .truncate()
                .child(if tool.title.is_empty() { tool.name.clone() } else { tool.title.clone() }),
        )
        .child(div().flex_shrink_0().text_xs().text_color(view.palette.tertiary).child(tool.name.clone()))
}

fn render_tool_status(tool: &ToolCard, palette: Palette) -> AnyElement {
    if tool.running {
        Spinner::new().xsmall().color(palette.secondary).into_any_element()
    } else if tool.is_error {
        Icon::new(IconName::TriangleAlert).xsmall().text_color(palette.orange).into_any_element()
    } else if let Some(badge) = tool.badge {
        render_tool_badge(badge, palette)
    } else {
        Icon::new(IconName::Check).xsmall().text_color(palette.green).into_any_element()
    }
}

fn render_tool_badge(badge: char, palette: Palette) -> AnyElement {
    div()
        .px_1p5()
        .rounded(px(4.))
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .bg(if badge == 'A' { palette.green.opacity(0.18) } else { palette.orange.opacity(0.18) })
        .text_color(if badge == 'A' { palette.green } else { palette.orange })
        .child(badge.to_string())
        .into_any_element()
}

fn render_tool_detail(view: &ToolView) -> impl IntoElement {
    let id = view.id;
    let palette = view.palette;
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
        .font_family(view.mono.clone())
        .text_color(palette.secondary)
        .child(view.tool.detail.clone())
}

pub(super) fn render_cross_workspace(tool: &ToolCard, incoming: bool, palette: Palette) -> AnyElement {
    let header = render_cross_header(tool, incoming, palette);
    v_flex()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(px(12.))
        .bg(palette.panel)
        .border_1()
        .border_color(palette.panel_edge)
        .child(header)
        .when_some(tool.subtitle.clone(), |card, task| card.child(div().text_sm().child(task)))
        .when(!incoming && !tool.running && !tool.detail.is_empty(), |card| {
            let reply: String = tool.detail.chars().take(400).collect();
            card.child(div().text_sm().text_color(palette.secondary).child(format!("↩ {reply}")))
        })
        .into_any_element()
}

fn render_cross_header(tool: &ToolCard, is_incoming: bool, palette: Palette) -> impl IntoElement {
    let status = render_cross_status(tool, is_incoming, palette);
    h_flex()
        .gap_2()
        .child(
            Icon::new(if is_incoming { IconName::Inbox } else { IconName::Send })
                .xsmall()
                .text_color(palette.accent),
        )
        .map(|row| {
            if is_incoming {
                row.child(div().text_sm().child("Incoming from another workspace"))
            } else {
                row.child(render_chip("this workspace".into(), palette))
                    .child(Icon::new(IconName::ArrowRight).xsmall().text_color(palette.secondary))
                    .child(render_chip(if tool.title.is_empty() { "workspace".into() } else { tool.title.clone() }, palette))
            }
        })
        .child(div().flex_1())
        .child(status)
}

fn render_cross_status(tool: &ToolCard, is_incoming: bool, palette: Palette) -> AnyElement {
    if tool.running {
        h_flex()
            .gap_1()
            .text_xs()
            .text_color(palette.secondary)
            .child(Spinner::new().xsmall())
            .child(if is_incoming { "working…" } else { "waiting…" })
            .into_any_element()
    } else if tool.is_error {
        Icon::new(IconName::TriangleAlert).xsmall().text_color(palette.orange).into_any_element()
    } else {
        Icon::new(IconName::CircleCheck).xsmall().text_color(palette.green).into_any_element()
    }
}

fn render_chip(text: String, palette: Palette) -> Div {
    div().px_2().py_0p5().rounded_full().bg(palette.hover).text_xs().child(text)
}
