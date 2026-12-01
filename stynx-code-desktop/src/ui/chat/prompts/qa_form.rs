use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use crate::state::qa::QaQuestion;
use crate::ui::theme::Palette;

use super::PromptsView;

const OTHER: &str = "__other__";

impl PromptsView {
    fn toggle_option(&mut self, index: usize, label: &str, multi: bool, cx: &mut Context<Self>) {
        let picked = self.selections.entry(index).or_default();
        if multi && label != OTHER {
            picked.retain(|existing| existing != OTHER);
            if let Some(at) = picked.iter().position(|existing| existing == label) {
                picked.remove(at);
            } else {
                picked.push(label.to_string());
            }
        } else {
            *picked = vec![label.to_string()];
        }
        cx.notify();
    }

    fn send_answers(&mut self, questions: &[QaQuestion], cx: &mut Context<Self>) {
        let lines: Vec<String> = questions
            .iter()
            .enumerate()
            .map(|(index, qa)| {
                let picked = self.selections.get(&index).cloned().unwrap_or_default();
                let values: Vec<String> = picked
                    .iter()
                    .map(|label| {
                        if label == OTHER {
                            self.others
                                .get(index)
                                .map(|input| input.read(cx).value().trim().to_string())
                                .unwrap_or_default()
                        } else {
                            label.clone()
                        }
                    })
                    .collect();
                format!("{}: {}", qa.header, values.join(", "))
            })
            .collect();
        let answer = lines.join("\n");
        self.chat.update(cx, |chat, cx| chat.respond_question(Some(answer), cx));
    }

    pub(super) fn render_qa(&self, questions: Vec<QaQuestion>, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let all_answered = (0..questions.len())
            .all(|index| self.selections.get(&index).is_some_and(|picked| !picked.is_empty()));
        let rows = questions.iter().enumerate().map(|(index, qa)| {
            let picked = self.selections.get(&index).cloned().unwrap_or_default();
            let multi = qa.multi_select;
            let option_rows = qa
                .options
                .iter()
                .map(|option| (option.label.clone(), option.description.clone()))
                .chain(std::iter::once((OTHER.to_string(), String::new())))
                .map(|(label, description)| {
                    let selected = picked.contains(&label);
                    let toggle_label = label.clone();
                    let title = if label == OTHER { "Other".to_string() } else { label.clone() };
                    h_flex()
                        .id(SharedString::from(format!("qa-{index}-{label}")))
                        .items_start()
                        .gap_2()
                        .px_2()
                        .py_1p5()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .when(selected, |row| row.bg(palette.accent_soft))
                        .hover(move |style| style.bg(palette.hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_option(index, &toggle_label, multi, cx)
                        }))
                        .child(
                            Icon::new(match (multi, selected) {
                                (true, true) => IconName::SquareCheck,
                                (true, false) => IconName::Square,
                                (false, true) => IconName::CircleDot,
                                (false, false) => IconName::Circle,
                            })
                            .small()
                            .mt(px(1.))
                            .text_color(if selected { palette.accent } else { palette.secondary }),
                        )
                        .child(
                            v_flex()
                                .min_w_0()
                                .child(div().text_sm().child(title))
                                .when(!description.is_empty(), |column| {
                                    column.child(div().text_xs().text_color(palette.secondary).child(description))
                                }),
                        )
                });
            let other = picked.iter().any(|label| label == OTHER).then(|| self.others.get(index).cloned()).flatten();
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.secondary)
                        .child(qa.header.clone()),
                )
                .child(div().text_sm().child(qa.question.clone()))
                .children(option_rows)
                .when_some(other, |column, input| column.child(div().pl_6().child(Input::new(&input).small())))
        });
        let send_questions = questions.clone();
        v_flex()
            .gap_4()
            .p_4()
            .rounded(px(16.))
            .bg(palette.panel)
            .border_1()
            .border_color(palette.accent.opacity(0.35))
            .child(
                h_flex()
                    .gap_1()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Icon::new(IconName::MessagesSquare).small().text_color(palette.accent))
                    .child("Q&A"),
            )
            .children(rows)
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("qa-skip")
                            .label("Skip")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.chat.update(cx, |chat, cx| chat.respond_question(Some("(skipped)".into()), cx))
                            })),
                    )
                    .child(
                        Button::new("qa-send")
                            .primary()
                            .label("Send")
                            .disabled(!all_answered)
                            .on_click(cx.listener(move |this, _, _, cx| this.send_answers(&send_questions, cx))),
                    ),
            )
    }
}
