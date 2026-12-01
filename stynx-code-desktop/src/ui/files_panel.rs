use std::collections::{HashMap, HashSet};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::state::app_state::AppState;
use crate::state::chat::{ChangeKind, ChatEvent, ChatState, FileChange};
use crate::state::diff::{self, LineKind};
use crate::ui::theme::{self, Palette};

#[derive(Default)]
struct CardUi {
    expanded: Option<bool>,
    selected: HashSet<usize>,
}

/// The Chat-mode right panel: one diff card per file the agent changed.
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

    fn render_card(&self, change: &FileChange, is_last: bool, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let id = change.id;
        let ui = self.cards.get(&id);
        let expanded = ui.and_then(|ui| ui.expanded).unwrap_or(is_last);
        let selected_count = ui.map_or(0, |ui| ui.selected.len());
        let badge = match change.kind {
            ChangeKind::Write => 'A',
            ChangeKind::Edit => 'M',
        };
        let mono = cx.theme().mono_font_family.clone();
        let open_path = change.path.clone();
        let quote_change = change.clone();

        let header = h_flex()
            .id(SharedString::from(format!("change-{id}")))
            .gap_2()
            .px_3()
            .py_2()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_expanded(id, is_last, cx)))
            .child(
                Icon::new(if expanded { IconName::ChevronDown } else { IconName::ChevronRight })
                    .xsmall()
                    .text_color(palette.secondary),
            )
            .child(Icon::new(IconName::FileText).xsmall().text_color(palette.secondary))
            .child(div().flex_1().min_w_0().truncate().text_sm().font_family(mono.clone()).child(change.name.clone()))
            .when(selected_count > 0, |row| {
                row.child(
                    Button::new(SharedString::from(format!("quote-{id}")))
                        .xsmall()
                        .primary()
                        .icon(IconName::Quote)
                        .label(format!("Quote {selected_count} line{}", if selected_count == 1 { "" } else { "s" }))
                        .on_click(cx.listener(move |this, _, _, cx| this.quote(&quote_change, cx))),
                )
            })
            .when(change.adds > 0, |row| {
                row.child(div().text_xs().text_color(palette.green).child(format!("+{}", change.adds)))
            })
            .when(change.removes > 0, |row| {
                row.child(div().text_xs().text_color(palette.red).child(format!("-{}", change.removes)))
            })
            .child({
                let app = self.app.clone();
                Button::new(SharedString::from(format!("open-{id}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::CodeXml)
                    .tooltip("Open in Editor")
                    .on_click(move |_, _, cx| {
                        let path = open_path.clone();
                        app.update(cx, |app, cx| app.open_in_editor(path, cx))
                    })
            })
            .child(
                div()
                    .px_1p5()
                    .rounded(px(4.))
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .bg(if badge == 'A' { palette.green.opacity(0.18) } else { palette.orange.opacity(0.18) })
                    .text_color(if badge == 'A' { palette.green } else { palette.orange })
                    .child(badge.to_string()),
            );

        let body = expanded.then(|| {
            let selected = ui.map(|ui| ui.selected.clone()).unwrap_or_default();
            let rows: Vec<AnyElement> = if let Some(lines) = &change.diff {
                lines
                    .iter()
                    .enumerate()
                    .map(|(index, line)| {
                        let is_selected = selected.contains(&index);
                        let (sign, bg, fg) = match line.kind {
                            LineKind::Added => ("+", palette.added_bg, palette.green),
                            LineKind::Removed => ("-", palette.removed_bg, palette.red),
                            LineKind::Context => (" ", palette.text_bg.opacity(0.0), palette.tertiary),
                        };
                        h_flex()
                            .id(SharedString::from(format!("line-{id}-{index}")))
                            .items_start()
                            .gap_2()
                            .px_2()
                            .bg(if is_selected { palette.accent_soft } else { bg })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| this.toggle_line(id, index, cx)))
                            .child(
                                Icon::new(if is_selected { IconName::SquareCheck } else { IconName::Square })
                                    .xsmall()
                                    .mt(px(2.))
                                    .text_color(if is_selected { palette.accent } else { palette.quaternary }),
                            )
                            .child(div().w(px(10.)).text_color(fg).child(sign))
                            .child(div().flex_1().min_w_0().child(line.text.clone()))
                            .into_any_element()
                    })
                    .collect()
            } else {
                change
                    .lines
                    .iter()
                    .flatten()
                    .enumerate()
                    .map(|(index, text)| {
                        h_flex()
                            .items_start()
                            .gap_3()
                            .px_2()
                            .child(
                                div()
                                    .w(px(32.))
                                    .text_right()
                                    .text_color(palette.tertiary)
                                    .child((index + 1).to_string()),
                            )
                            .child(div().flex_1().min_w_0().child(text.clone()))
                            .into_any_element()
                    })
                    .collect()
            };
            v_flex()
                .border_t_1()
                .border_color(palette.separator)
                .py_1()
                .text_xs()
                .font_family(mono)
                .children(rows)
        });

        v_flex()
            .rounded(px(12.))
            .bg(palette.text_bg)
            .border_1()
            .border_color(palette.panel_edge)
            .overflow_hidden()
            .child(header)
            .children(body)
            .into_any_element()
    }
}

impl Render for FilesPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let changes = self.chat.read(cx).changes().to_vec();
        let last_id = changes.last().map(|change| change.id);
        let header = h_flex()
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
            });

        let body = if changes.is_empty() {
            v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_2()
                .child(Icon::new(IconName::FileSearch).large().text_color(palette.tertiary))
                .child(div().text_sm().text_color(palette.secondary).child("No changes yet"))
                .into_any_element()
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
