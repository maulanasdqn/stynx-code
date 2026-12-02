mod tool_cards;
mod user_bubble;

use std::collections::HashSet;

use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use crate::state::chat::{FeedItem, FeedKind};
use crate::ui::theme::{self, Palette};
use tool_cards::{render_action_card, render_cross_workspace};
use user_bubble::render_user_bubble;

const LABEL_MARK_SIZE: f32 = 14.;

#[derive(Default)]
pub struct FeedUi {
    pub expanded: HashSet<u64>,
}

pub type ToggleRow = std::rc::Rc<dyn Fn(u64, &mut App)>;

pub fn render_item(
    item: &FeedItem,
    ui: &Entity<FeedUi>,
    toggle: ToggleRow,
    streaming_last: bool,
    cx: &mut App,
) -> AnyElement {
    let palette = *theme::get_palette(cx);
    let expanded = ui.read(cx).expanded.contains(&item.id);
    match &item.kind {
        FeedKind::User { text, images, reference_count, context } => {
            render_user_bubble(item.id, text, images, *reference_count, context.as_deref(), palette, cx)
        }
        FeedKind::Assistant { text } => v_flex()
            .gap_1()
            .child(render_assistant_label(palette))
            .child(
                TextView::markdown(SharedString::from(format!("md-{}", item.id)), text.clone())
                    .selectable(true)
                    .stream_fade(streaming_last),
            )
            .into_any_element(),
        FeedKind::Thinking { text } => render_thinking(item.id, text, expanded, toggle, palette),
        FeedKind::Tool(tool) if tool.name == "message_workspace" => {
            render_cross_workspace(tool, false, palette)
        }
        FeedKind::Tool(tool) if tool.name == "incoming_workspace" => {
            render_cross_workspace(tool, true, palette)
        }
        FeedKind::Tool(tool) => render_action_card(item.id, tool, expanded, toggle, palette, cx),
        FeedKind::Compact { original_turns } => render_compaction(*original_turns, palette),
    }
}

fn render_assistant_label(palette: Palette) -> impl IntoElement {
    h_flex()
        .gap_1p5()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.secondary)
        .child(crate::ui::brand::render_mark(LABEL_MARK_SIZE))
        .child("Stynx")
}

fn render_compaction(original_turns: u32, palette: Palette) -> AnyElement {
    h_flex()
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
        .into_any_element()
}

fn render_thinking(id: u64, text: &str, expanded: bool, toggle: ToggleRow, palette: Palette) -> AnyElement {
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

pub fn render_typing_indicator(palette: Palette) -> AnyElement {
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
