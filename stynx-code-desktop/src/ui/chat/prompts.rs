use std::collections::HashMap;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};
use stynx_code_permission::PromptChoice;

use crate::state::chat::ChatState;
use crate::state::qa::QaQuestion;
use crate::ui::actions::{AllowOnce, DenyPermission};
use crate::ui::theme::{self, Palette};

const OTHER: &str = "__other__";

/// The cards that interrupt a turn: a permission request and the agent's
/// questions (free text or multiple choice).
pub struct PromptsView {
    chat: Entity<ChatState>,
    focus: FocusHandle,
    permission_id: Option<u64>,
    question_id: Option<u64>,
    answer: Entity<InputState>,
    selections: HashMap<usize, Vec<String>>,
    others: Vec<Entity<InputState>>,
    _subscriptions: Vec<Subscription>,
}

impl PromptsView {
    pub fn new(chat: Entity<ChatState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let answer = cx.new(|cx| InputState::new(window, cx).placeholder("Your answer…"));
        let subscriptions = vec![
            cx.observe_in(&chat, window, |this, _, window, cx| this.sync(window, cx)),
            cx.subscribe_in(&answer, window, |this, input, event: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let text = input.read(cx).value().trim().to_string();
                    if !text.is_empty() {
                        this.chat.update(cx, |chat, cx| chat.respond_question(Some(text), cx));
                    }
                }
            }),
        ];
        Self {
            chat,
            focus: cx.focus_handle(),
            permission_id: None,
            question_id: None,
            answer,
            selections: HashMap::new(),
            others: Vec::new(),
            _subscriptions: subscriptions,
        }
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chat = self.chat.read(cx);
        let permission_id = chat.permission().map(|prompt| prompt.id);
        let question = chat.question().cloned();

        if permission_id != self.permission_id {
            self.permission_id = permission_id;
            if permission_id.is_some() {
                window.focus(&self.focus, cx);
            }
        }

        let question_id = question.as_ref().map(|question| question.id);
        if question_id != self.question_id {
            self.question_id = question_id;
            self.selections.clear();
            self.answer.update(cx, |input, cx| input.set_value("", window, cx));
            let count = question.as_ref().and_then(|q| q.qa.as_ref()).map_or(0, Vec::len);
            self.others = (0..count)
                .map(|_| cx.new(|cx| InputState::new(window, cx).placeholder("Type your answer…")))
                .collect();
            if question.as_ref().is_some_and(|question| question.qa.is_none()) {
                self.answer.update(cx, |input, cx| input.focus(window, cx));
            }
        }
    }

    fn respond_permission(&mut self, choice: PromptChoice, cx: &mut Context<Self>) {
        self.chat.update(cx, |chat, cx| {
            chat.respond_permission(choice, cx);
            chat.focus_composer(cx);
        });
    }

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

    fn render_permission(&self, tool_name: String, description: String, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mono = cx.theme().mono_font_family.clone();
        v_flex()
            .id("permission-card")
            .key_context("PermissionCard")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &AllowOnce, _, cx| this.respond_permission(PromptChoice::AllowOnce, cx)))
            .on_action(cx.listener(|this, _: &DenyPermission, _, cx| this.respond_permission(PromptChoice::Deny, cx)))
            .gap_2()
            .p_4()
            .rounded(px(16.))
            .bg(palette.panel)
            .border_1()
            .border_color(palette.orange.opacity(0.45))
            .child(
                h_flex()
                    .gap_1()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Icon::new(IconName::ShieldCheck).small().text_color(palette.orange))
                    .child("Permission required"),
            )
            .child(div().text_sm().font_family(mono).child(tool_name))
            .when(!description.is_empty(), |card| {
                card.child(
                    div()
                        .max_h(px(240.))
                        .id("permission-description")
                        .overflow_y_scroll()
                        .text_sm()
                        .child(TextView::markdown("permission-md", description).selectable(true)),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("perm-deny")
                            .label("Deny")
                            .on_click(cx.listener(|this, _, _, cx| this.respond_permission(PromptChoice::Deny, cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("perm-always")
                            .label("Allow Always")
                            .on_click(cx.listener(|this, _, _, cx| this.respond_permission(PromptChoice::AllowAlways, cx))),
                    )
                    .child(
                        Button::new("perm-once")
                            .primary()
                            .label("Allow Once")
                            .on_click(cx.listener(|this, _, _, cx| this.respond_permission(PromptChoice::AllowOnce, cx))),
                    ),
            )
    }

    fn render_question(&self, question: String, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let has_text = !self.answer.read(cx).value().trim().is_empty();
        let answer = self.answer.clone();
        v_flex()
            .gap_3()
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
                    .child(Icon::new(IconName::MessageCircleQuestionMark).small().text_color(palette.accent))
                    .child("Stynx asks"),
            )
            .child(div().text_sm().child(TextView::markdown("question-md", question).selectable(true)))
            .child(Input::new(&self.answer))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("question-cancel")
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.chat.update(cx, |chat, cx| chat.respond_question(None, cx))
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("question-send")
                            .primary()
                            .label("Send")
                            .disabled(!has_text)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let text = answer.read(cx).value().to_string();
                                this.chat.update(cx, |chat, cx| chat.respond_question(Some(text), cx))
                            })),
                    ),
            )
    }

    fn render_qa(&self, questions: Vec<QaQuestion>, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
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

impl Render for PromptsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let chat = self.chat.read(cx);
        let permission = chat.permission().cloned();
        let question = chat.question().cloned();
        v_flex()
            .gap_3()
            .when_some(permission, |column, prompt| {
                column.child(self.render_permission(prompt.tool_name, prompt.description, palette, cx))
            })
            .when_some(question, |column, question| match question.qa {
                Some(questions) => column.child(self.render_qa(questions, palette, cx).into_any_element()),
                None => column.child(self.render_question(question.question, palette, cx).into_any_element()),
            })
    }
}
