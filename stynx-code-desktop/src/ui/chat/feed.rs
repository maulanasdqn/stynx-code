use std::collections::HashSet;

use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, img,
    prelude::FluentBuilder as _, px, StyledImage as _,
};

use crate::state::chat::{FeedItem, FeedKind, ToolCard};
use crate::ui::theme::{self, Palette};

/// Presentation-only state of transcript rows: which cards are expanded.
#[derive(Default)]
pub struct FeedUi {
    pub expanded: HashSet<u64>,
}

/// Toggles a row's expansion; `on_toggled` remeasures the row.
pub type ToggleRow = std::rc::Rc<dyn Fn(u64, &mut App)>;

pub fn render_item(
    item: &FeedItem,
    ui: &Entity<FeedUi>,
    toggle: ToggleRow,
    streaming_last: bool,
    cx: &mut App,
) -> AnyElement {
    let palette = *theme::palette(cx);
    let expanded = ui.read(cx).expanded.contains(&item.id);
    match &item.kind {
        FeedKind::User { text, images, reference_count, context } => {
            user_bubble(item.id, text, images, *reference_count, context.as_deref(), palette, cx)
        }
        FeedKind::Assistant { text } => v_flex()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.secondary)
                    .child("Stynx"),
            )
            .child(
                TextView::markdown(SharedString::from(format!("md-{}", item.id)), text.clone())
                    .selectable(true)
                    .stream_fade(streaming_last),
            )
            .into_any_element(),
        FeedKind::Thinking { text } => thinking(item.id, text, expanded, toggle, palette),
        FeedKind::Tool(tool) if tool.name == "message_workspace" => {
            cross_workspace(tool, false, palette)
        }
        FeedKind::Tool(tool) if tool.name == "incoming_workspace" => {
            cross_workspace(tool, true, palette)
        }
        FeedKind::Tool(tool) => action_card(item.id, tool, expanded, toggle, palette, cx),
        FeedKind::Compact { original_turns } => h_flex()
            .gap_3()
            .py_1()
            .child(div().flex_1().h(px(1.)).bg(palette.separator))
            .child(
                h_flex()
                    .gap_1()
                    .text_xs()
                    .text_color(palette.secondary)
                    .child(Icon::new(IconName::RotateCcw).xsmall())
                    .child(format!("Context compacted · {original_turns} turns summarised")),
            )
            .child(div().flex_1().h(px(1.)).bg(palette.separator))
            .into_any_element(),
    }
}

fn user_bubble(
    id: u64,
    text: &str,
    images: &[crate::state::chat::Attachment],
    reference_count: usize,
    context: Option<&str>,
    palette: Palette,
    cx: &App,
) -> AnyElement {
    let mono = cx.theme().mono_font_family.clone();
    h_flex()
        .w_full()
        .justify_end()
        .child(
            v_flex()
                .items_end()
                .gap_1()
                .max_w(gpui_kit::relative(0.78))
                .when(!images.is_empty(), |column| {
                    column.child(h_flex().gap_2().flex_wrap().justify_end().children(images.iter().map(
                        |image| {
                            div()
                                .size(px(120.))
                                .rounded(px(12.))
                                .overflow_hidden()
                                .child(img(image.image.clone()).size_full().object_fit(gpui_kit::ObjectFit::Cover))
                        },
                    )))
                })
                .when(!text.is_empty(), |column| {
                    column.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(px(16.))
                            .bg(palette.user_bubble)
                            .text_color(palette.user_bubble_text)
                            .child(
                                TextView::markdown(SharedString::from(format!("user-{id}")), text.to_string())
                                    .selectable(true),
                            ),
                    )
                })
                .when_some(context, |column, context| {
                    column.child(
                        h_flex()
                            .gap_1()
                            .text_xs()
                            .text_color(palette.secondary)
                            .child(Icon::new(IconName::TextCursor).xsmall())
                            .child(div().font_family(mono.clone()).child(context.to_string())),
                    )
                })
                .when(reference_count > 0, |column| {
                    column.child(
                        h_flex()
                            .gap_1()
                            .text_xs()
                            .text_color(palette.secondary)
                            .child(Icon::new(IconName::FilePlus).xsmall())
                            .child(format!(
                                "{reference_count} reference{}",
                                if reference_count == 1 { "" } else { "s" }
                            )),
                    )
                }),
        )
        .into_any_element()
}

fn thinking(id: u64, text: &str, expanded: bool, toggle: ToggleRow, palette: Palette) -> AnyElement {
    v_flex()
        .id(SharedString::from(format!("thinking-{id}")))
        .gap_1()
        .px_3()
        .py_2()
        .rounded(px(12.))
        .bg(palette.hover)
        .cursor_pointer()
        .on_click(move |_, _, cx| toggle(id, cx))
        .child(
            h_flex()
                .gap_1()
                .text_xs()
                .text_color(palette.secondary)
                .child(Icon::new(IconName::Brain).xsmall())
                .child("Thinking")
                .child(div().flex_1())
                .child(Icon::new(if expanded { IconName::ChevronUp } else { IconName::ChevronDown }).xsmall()),
        )
        .child(
            div().text_sm().text_color(palette.secondary).child(
                TextView::markdown(SharedString::from(format!("think-{id}")), text.to_string())
                    .selectable(expanded)
                    .when(!expanded, |view| view.max_lines(3)),
            ),
        )
        .into_any_element()
}

fn tool_glyph(name: &str) -> (IconName, bool) {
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

fn action_card(
    id: u64,
    tool: &ToolCard,
    expanded: bool,
    toggle: ToggleRow,
    palette: Palette,
    cx: &App,
) -> AnyElement {
    let (glyph, accent) = tool_glyph(&tool.name);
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

fn cross_workspace(tool: &ToolCard, incoming: bool, palette: Palette) -> AnyElement {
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

pub fn typing_indicator(palette: Palette) -> AnyElement {
    h_flex()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(px(14.))
        .bg(palette.hover)
        .child(Spinner::new().xsmall().color(palette.secondary))
        .child(div().text_sm().text_color(palette.secondary).child("Stynx is thinking…"))
        .into_any_element()
}
