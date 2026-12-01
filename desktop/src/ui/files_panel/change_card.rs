use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use crate::state::chat::{ChangeKind, FileChange};
use crate::state::diff::LineKind;
use crate::ui::theme::Palette;

use super::FilesPanel;

struct CardView<'a> {
    change: &'a FileChange,
    is_last: bool,
    is_expanded: bool,
    mono: SharedString,
    palette: Palette,
}

impl FilesPanel {
    pub(super) fn render_card(&self, change: &FileChange, is_last: bool, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let is_expanded = self.cards.get(&change.id).and_then(|ui| ui.expanded).unwrap_or(is_last);
        let mono = cx.theme().mono_font_family.clone();
        let card = CardView { change, is_last, is_expanded, mono, palette };
        let header = self.render_card_header(&card, cx);
        let body = is_expanded.then(|| self.render_card_body(&card, cx));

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

    fn render_card_header(&self, card: &CardView, cx: &mut Context<Self>) -> Stateful<Div> {
        let change = card.change;
        let id = change.id;
        let is_last = card.is_last;
        let palette = card.palette;
        let selected_count = self.cards.get(&id).map_or(0, |ui| ui.selected.len());

        h_flex()
            .id(SharedString::from(format!("change-{id}")))
            .gap_2()
            .px_3()
            .py_2()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_expanded(id, is_last, cx)))
            .child(
                Icon::new(if card.is_expanded { IconName::ChevronDown } else { IconName::ChevronRight })
                    .xsmall()
                    .text_color(palette.secondary),
            )
            .child(Icon::new(IconName::FileText).xsmall().text_color(palette.secondary))
            .child(div().flex_1().min_w_0().truncate().text_sm().font_family(card.mono.clone()).child(change.name.clone()))
            .when(selected_count > 0, |row| row.child(Self::render_quote_button(change, selected_count, cx)))
            .when(change.adds > 0, |row| {
                row.child(div().text_xs().text_color(palette.green).child(format!("+{}", change.adds)))
            })
            .when(change.removes > 0, |row| {
                row.child(div().text_xs().text_color(palette.red).child(format!("-{}", change.removes)))
            })
            .child(self.render_open_button(change))
            .child(render_badge(change.kind, palette))
    }

    fn render_quote_button(change: &FileChange, selected_count: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let id = change.id;
        let quote_change = change.clone();
        Button::new(SharedString::from(format!("quote-{id}")))
            .xsmall()
            .primary()
            .icon(IconName::Quote)
            .label(format!("Quote {selected_count} line{}", if selected_count == 1 { "" } else { "s" }))
            .on_click(cx.listener(move |this, _, _, cx| this.quote(&quote_change, cx)))
    }

    fn render_open_button(&self, change: &FileChange) -> impl IntoElement {
        let id = change.id;
        let open_path = change.path.clone();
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
    }

    fn render_card_body(&self, card: &CardView, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self
            .render_diff_rows(card, cx)
            .unwrap_or_else(|| render_plain_rows(card.change, card.palette));
        v_flex()
            .border_t_1()
            .border_color(card.palette.separator)
            .py_1()
            .text_xs()
            .font_family(card.mono.clone())
            .children(rows)
    }

    fn render_diff_rows(&self, card: &CardView, cx: &mut Context<Self>) -> Option<Vec<AnyElement>> {
        let lines = card.change.diff.as_ref()?;
        let id = card.change.id;
        let palette = card.palette;
        let selected = self.cards.get(&id).map(|ui| ui.selected.clone()).unwrap_or_default();
        let rows = lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                let is_selected = selected.contains(&index);
                let (sign, bg, fg) = get_line_style(line.kind, palette);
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
            .collect();
        Some(rows)
    }
}

fn get_line_style(kind: LineKind, palette: Palette) -> (&'static str, Hsla, Hsla) {
    match kind {
        LineKind::Added => ("+", palette.added_bg, palette.green),
        LineKind::Removed => ("-", palette.removed_bg, palette.red),
        LineKind::Context => (" ", palette.text_bg.opacity(0.0), palette.tertiary),
    }
}

fn render_plain_rows(change: &FileChange, palette: Palette) -> Vec<AnyElement> {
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
}

fn render_badge(kind: ChangeKind, palette: Palette) -> impl IntoElement {
    let badge = match kind {
        ChangeKind::Write => 'A',
        ChangeKind::Edit => 'M',
    };
    div()
        .px_1p5()
        .rounded(px(4.))
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .bg(if badge == 'A' { palette.green.opacity(0.18) } else { palette.orange.opacity(0.18) })
        .text_color(if badge == 'A' { palette.green } else { palette.orange })
        .child(badge.to_string())
}
