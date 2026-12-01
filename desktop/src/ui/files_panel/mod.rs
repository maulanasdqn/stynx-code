mod change_card;

use std::collections::{HashMap, HashSet};

use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::state::app_state::AppState;
use crate::state::chat::{ChatEvent, ChatState, FileChange};
use crate::state::diff;
use crate::ui::theme;

#[derive(Default)]
struct CardUi {
    expanded: Option<bool>,
    selected: HashSet<usize>,
}

pub struct FilesPanel {
    app: Entity<AppState>,
    chat: Entity<ChatState>,
    cards: HashMap<u64, CardUi>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl FilesPanel {
    pub fn new(app: Entity<AppState>, chat: Entity<ChatState>, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![
            cx.observe(&chat, |_, _, cx| cx.notify()),
            cx.subscribe(&chat, |this, _, event, cx| {
                if let ChatEvent::ChangeRecorded = event {
                    this.scroll.scroll_to_bottom();
                    cx.notify();
                }
            }),
        ];
        Self { app, chat, cards: HashMap::new(), scroll: ScrollHandle::new(), _subscriptions: subscriptions }
    }

    fn toggle_expanded(&mut self, id: u64, default: bool, cx: &mut Context<Self>) {
        let card = self.cards.entry(id).or_default();
        let next = !card.expanded.unwrap_or(default);
        card.expanded = Some(next);
        if !next {
            card.selected.clear();
        }
        cx.notify();
    }

    fn toggle_line(&mut self, id: u64, line: usize, cx: &mut Context<Self>) {
        let selected = &mut self.cards.entry(id).or_default().selected;
        if !selected.remove(&line) {
            selected.insert(line);
        }
        cx.notify();
    }

    fn quote(&mut self, change: &FileChange, cx: &mut Context<Self>) {
        let Some(card) = self.cards.get_mut(&change.id) else { return };
        let Some(lines) = &change.diff else { return };
        let mut picked: Vec<usize> = card.selected.drain().collect();
        picked.sort_unstable();
        let block = diff::quote(&change.path, picked.iter().filter_map(|index| lines.get(*index)));
        self.chat.update(cx, |chat, cx| {
            chat.append_draft(block, cx);
            chat.focus_composer(cx);
        });
        cx.notify();
    }
}

impl Render for FilesPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let changes = self.chat.read(cx).changes().to_vec();
        let last_id = changes.last().map(|change| change.id);
        let header = render_header(&changes, palette);

        let body = if changes.is_empty() {
            render_empty_state(palette)
        } else {
            v_flex()
                .id("changes-list")
                .flex_1()
                .min_h_0()
                .track_scroll(&self.scroll)
                .overflow_y_scrollbar()
                .p_3()
                .gap_2()
                .children(
                    changes
                        .iter()
                        .map(|change| self.render_card(change, Some(change.id) == last_id, palette, cx)),
                )
                .into_any_element()
        };

        v_flex()
            .size_full()
            .rounded(px(18.))
            .bg(palette.panel)
            .border_1()
            .border_color(palette.panel_edge)
            .overflow_hidden()
            .child(header)
            .child(body)
    }
}

fn render_header(changes: &[FileChange], palette: theme::Palette) -> impl IntoElement {
    h_flex()
        .gap_2()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(palette.separator)
        .child(Icon::new(IconName::Diff).small().text_color(palette.secondary))
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Diff"))
        .child(div().flex_1())
        .when(!changes.is_empty(), |row| {
            row.child(
                div()
                    .px_2()
                    .rounded_full()
                    .bg(palette.hover)
                    .text_xs()
                    .text_color(palette.secondary)
                    .child(changes.len().to_string()),
            )
        })
}

fn render_empty_state(palette: theme::Palette) -> AnyElement {
    v_flex()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_2()
        .child(Icon::new(IconName::FileSearch).large().text_color(palette.tertiary))
        .child(div().text_sm().text_color(palette.secondary).child("No changes yet"))
        .into_any_element()
}
