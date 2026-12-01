use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Entity, ParentElement as _, PromptLevel, SharedString, Styled as _,
    Window, div,
};

use crate::ui::theme;

type SubmitFn = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub struct TextPrompt {
    pub title: SharedString,
    pub hint: Option<SharedString>,
    pub placeholder: SharedString,
    pub initial: String,
    pub masked: bool,
    pub ok_label: SharedString,
}

impl TextPrompt {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            hint: None,
            placeholder: SharedString::default(),
            initial: String::new(),
            masked: false,
            ok_label: "Save".into(),
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn initial(mut self, initial: impl Into<String>) -> Self {
        self.initial = initial.into();
        self
    }

    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    pub fn ok_label(mut self, label: impl Into<SharedString>) -> Self {
        self.ok_label = label.into();
        self
    }

    /// Opens a modal with one text field. `on_submit` runs with the trimmed,
    /// non-empty value on Enter or the confirm button.
    pub fn open(
        self,
        window: &mut Window,
        cx: &mut App,
        on_submit: impl Fn(String, &mut Window, &mut App) + 'static,
    ) {
        let input: Entity<InputState> = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder(self.placeholder.clone())
                .masked(self.masked);
            state.set_value(self.initial.clone(), window, cx);
            state
        });
        let on_submit: SubmitFn = Rc::new(on_submit);
        let submit = {
            let input = input.clone();
            let on_submit = on_submit.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let value = input.read(cx).value().trim().to_string();
                if value.is_empty() {
                    return;
                }
                window.close_dialog(cx);
                on_submit(value, window, cx);
            })
        };
        {
            let submit = submit.clone();
            // Detached: the subscription ends when the field is released with
            // the dialog.
            window
                .subscribe(&input, cx, move |_, event, window, cx| {
                    if let InputEvent::PressEnter { .. } = event {
                        submit(window, cx);
                    }
                })
                .detach();
        }
        input.update(cx, |state, cx| state.focus(window, cx));

        let title = self.title;
        let hint = self.hint;
        let ok_label = self.ok_label;
        window.open_dialog(cx, move |dialog, _, cx| {
            let palette = *theme::palette(cx);
            let submit = submit.clone();
            dialog
                .w(gpui_kit::px(460.))
                .title(title.clone())
                .child(
                    v_flex()
                        .gap_3()
                        .when_some_hint(hint.clone(), palette.secondary)
                        .child(Input::new(&input)),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("prompt-cancel")
                                .label("Cancel")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("prompt-ok")
                                .primary()
                                .label(ok_label.clone())
                                .on_click(move |_, window, cx| submit(window, cx)),
                        ),
                )
        });
    }
}

trait HintExt {
    fn when_some_hint(self, hint: Option<SharedString>, color: gpui_kit::Hsla) -> Self;
}

impl HintExt for gpui_kit::Div {
    fn when_some_hint(self, hint: Option<SharedString>, color: gpui_kit::Hsla) -> Self {
        match hint {
            Some(hint) => self.child(div().text_sm().text_color(color).child(hint)),
            None => self,
        }
    }
}

/// A native warning dialog; `on_confirm` runs when the destructive button is
/// chosen.
pub fn confirm_destructive(
    window: &mut Window,
    cx: &mut App,
    title: &str,
    message: &str,
    ok_label: &str,
    on_confirm: impl FnOnce(&mut App) + 'static,
) {
    let answer = window.prompt(PromptLevel::Warning, title, Some(message), &[ok_label, "Cancel"], cx);
    cx.spawn(async move |cx| {
        if answer.await == Ok(0) {
            cx.update(on_confirm);
        }
    })
    .detach();
}
