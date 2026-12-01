mod prompt_cards;
mod qa_form;

use std::collections::HashMap;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::v_flex;
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, prelude::FluentBuilder as _,
};
use stynx_agent::permission::PromptChoice;

use crate::state::chat::ChatState;
use crate::ui::theme;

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
}

impl Render for PromptsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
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
