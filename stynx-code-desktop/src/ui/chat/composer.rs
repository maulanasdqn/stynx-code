use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, MoveDown, MoveUp, Paste, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, ClipboardEntry, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, img,
    prelude::FluentBuilder as _, px, StyledImage as _,
};

use std::rc::Rc;

use crate::state::app_state::{AppState, ViewMode};
use crate::state::chat::{ChatEvent, ChatState, MessageContext};
use crate::state::mentions;
use crate::ui::theme;

const MAX_ROWS: usize = 14;
const DEFAULT_PLACEHOLDER: &str = "Ask stynx…";

/// What the Code-mode agent panel adds to the composer: the editor context
/// sent with each message, the chip shown above the field, and a
/// placeholder naming the open file.
#[derive(Clone)]
pub struct AgentHooks {
    pub context: ContextFn,
    pub above: AboveFn,
    pub placeholder: Rc<dyn Fn(&App) -> SharedString>,
}

pub type ContextFn = Rc<dyn Fn(&App) -> Option<MessageContext>>;
pub type AboveFn = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// The message box under the transcript. One instance serves both the Chat
/// layout and the Code-mode agent panel, so a draft survives a mode switch.
pub struct Composer {
    app: Entity<AppState>,
    chat: Entity<ChatState>,
    input: Entity<TextareaState>,
    hooks: Option<AgentHooks>,
    placeholder: SharedString,
    mention_index: usize,
    _subscriptions: Vec<Subscription>,
}

impl Composer {
    pub fn new(
        app: Entity<AppState>,
        chat: Entity<ChatState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, MAX_ROWS)
                .submit_on_enter(true)
                .placeholder(DEFAULT_PLACEHOLDER)
        });
        let subscriptions = vec![
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { shift: false, .. } => this.submit(window, cx),
                InputEvent::Change => {
                    this.mention_index = 0;
                    cx.notify();
                }
                _ => {}
            }),
            cx.subscribe_in(&chat, window, |this, _, event: &ChatEvent, window, cx| match event {
                ChatEvent::SetDraft(text) => this.set_text(text.clone(), window, cx),
                ChatEvent::AppendDraft(block) => {
                    let current = this.input.read(cx).value().to_string();
                    let next = if current.is_empty() { block.clone() } else { format!("{current}\n{block}") };
                    this.set_text(next, window, cx);
                }
                ChatEvent::FocusComposer => this.focus(window, cx),
                _ => {}
            }),
            cx.observe_in(&app, window, |this, _, window, cx| this.refresh_placeholder(window, cx)),
        ];
        Self {
            app,
            chat,
            input,
            hooks: None,
            placeholder: DEFAULT_PLACEHOLDER.into(),
            mention_index: 0,
            _subscriptions: subscriptions,
        }
    }

    pub fn set_agent_hooks(&mut self, hooks: AgentHooks, window: &mut Window, cx: &mut Context<Self>) {
        self.hooks = Some(hooks);
        self.refresh_placeholder(window, cx);
    }

    /// The hooks apply only while the composer sits in the agent panel.
    fn active_hooks(&self, cx: &App) -> Option<&AgentHooks> {
        self.hooks.as_ref().filter(|_| self.app.read(cx).view_mode() == ViewMode::Code)
    }

    pub fn refresh_placeholder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = match self.active_hooks(cx) {
            Some(hooks) => (hooks.placeholder)(cx),
            None => DEFAULT_PLACEHOLDER.into(),
        };
        if placeholder != self.placeholder {
            self.placeholder = placeholder.clone();
            self.input.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
        }
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn set_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            let end = text.len();
            input.set_value(text, window, cx);
            input.set_selected_range(end..end, cx);
            input.focus(window, cx);
        });
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chat.read(cx).is_streaming() && self.input.read(cx).value().trim().is_empty() {
            return;
        }
        if let Some(path) = self.selected_mention(cx) {
            self.apply_mention(&path, window, cx);
            return;
        }
        let text = self.input.read(cx).value().to_string();
        let images = self.chat.update(cx, |chat, _| chat.take_attachments());
        if text.trim().is_empty() && images.is_empty() {
            return;
        }
        let context = self.active_hooks(cx).and_then(|hooks| (hooks.context)(cx));
        self.input.update(cx, |input, cx| input.set_value("", window, cx));
        self.chat.update(cx, |chat, cx| chat.send(text, images, context, cx));
    }

    fn suggestions(&self, cx: &App) -> Vec<String> {
        let text = self.input.read(cx).value();
        let Some(query) = mentions::current(&text) else { return Vec::new() };
        let index = self.app.read(cx).file_index();
        mentions::suggestions(&index, query).into_iter().cloned().collect()
    }

    fn selected_mention(&self, cx: &App) -> Option<String> {
        let suggestions = self.suggestions(cx);
        suggestions.get(self.mention_index.min(suggestions.len().saturating_sub(1))).cloned()
    }

    fn apply_mention(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        self.set_text(mentions::apply(&text, path), window, cx);
    }

    fn on_up(&mut self, _: &MoveUp, window: &mut Window, cx: &mut Context<Self>) {
        let suggestions = self.suggestions(cx);
        if !suggestions.is_empty() {
            self.mention_index = self.mention_index.saturating_sub(1);
            cx.notify();
            return;
        }
        let current = self.input.read(cx).value().to_string();
        match self.chat.update(cx, |chat, _| chat.history_up(&current)) {
            Some(previous) => self.set_text(previous, window, cx),
            None => cx.propagate(),
        }
    }

    fn on_down(&mut self, _: &MoveDown, window: &mut Window, cx: &mut Context<Self>) {
        let suggestions = self.suggestions(cx);
        if !suggestions.is_empty() {
            self.mention_index = (self.mention_index + 1).min(suggestions.len() - 1);
            cx.notify();
            return;
        }
        match self.chat.update(cx, |chat, _| chat.history_down()) {
            Some(next) => self.set_text(next, window, cx),
            None => cx.propagate(),
        }
    }

    /// Images on the clipboard become attachments and a bare link becomes a
    /// reference document; anything else pastes as text.
    fn on_paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            cx.propagate();
            return;
        };
        let mut attached = false;
        for entry in item.entries() {
            if let ClipboardEntry::Image(image) = entry {
                attached |= self.chat.update(cx, |chat, cx| chat.attach_clipboard_image(image, cx));
            }
        }
        if attached {
            return;
        }
        let text = item.text().unwrap_or_default();
        if !self.chat.update(cx, |chat, cx| chat.add_reference_url(&text, cx)) {
            cx.propagate();
        }
    }

    fn render_mentions(&self, suggestions: &[String], cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let mono = cx.theme().mono_font_family.clone();
        let selected = self.mention_index.min(suggestions.len().saturating_sub(1));
        v_flex()
            .p_1()
            .gap_0p5()
            .border_b_1()
            .border_color(palette.separator)
            .children(suggestions.iter().enumerate().map(|(index, path)| {
                let apply_path = path.clone();
                h_flex()
                    .id(SharedString::from(format!("mention-{path}")))
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(index == selected, |row| row.bg(palette.accent_soft))
                    .hover(move |style| style.bg(palette.hover))
                    .on_click(cx.listener(move |this, _, window, cx| this.apply_mention(&apply_path, window, cx)))
                    .child(Icon::new(IconName::File).xsmall().text_color(palette.secondary))
                    .child(div().text_xs().font_family(mono.clone()).truncate().child(path.clone()))
            }))
    }

    fn render_attachments(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let attachments = self.chat.read(cx).attachments().to_vec();
        if attachments.is_empty() {
            return None;
        }
        let palette = *theme::palette(cx);
        Some(h_flex().gap_2().px_3().pt_3().children(attachments.into_iter().map(|attachment| {
            let chat = self.chat.clone();
            let id = attachment.id;
            div()
                .relative()
                .size(px(56.))
                .rounded(px(10.))
                .overflow_hidden()
                .border_1()
                .border_color(palette.separator)
                .child(img(attachment.image.clone()).size_full().object_fit(gpui_kit::ObjectFit::Cover))
                .child(
                    div().absolute().top_0p5().right_0p5().child(
                        Button::new(SharedString::from(format!("remove-image-{id}")))
                            .xsmall()
                            .icon(IconName::CircleX)
                            .ghost()
                            .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.remove_attachment(id, cx))),
                    ),
                )
        })))
    }
}

impl Focusable for Composer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let chat = self.chat.read(cx);
        let streaming = chat.is_streaming();
        let has_attachments = !chat.attachments().is_empty();
        let has_text = !self.input.read(cx).value().trim().is_empty();
        let can_send = !streaming && (has_text || has_attachments);
        let suggestions = self.suggestions(cx);
        let above = self.active_hooks(cx).cloned().map(|hooks| (hooks.above)(window, cx));

        let send = if streaming {
            let chat = self.chat.clone();
            Button::new("stop")
                .icon(IconName::CircleStop)
                .danger()
                .rounded(gpui_kit::component::button::ButtonRounded::Large)
                .tooltip("Stop")
                .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.cancel(cx)))
        } else {
            Button::new("send")
                .icon(IconName::ArrowUp)
                .primary()
                .disabled(!can_send)
                .tooltip("Send")
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
        };

        v_flex()
            .id("composer")
            .key_context("Composer")
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_paste))
            .w_full()
            .rounded(px(18.))
            .bg(palette.panel)
            .border_1()
            .border_color(palette.panel_edge)
            .shadow_md()
            .overflow_hidden()
            .when(!suggestions.is_empty(), |composer| composer.child(self.render_mentions(&suggestions, cx)))
            .children(self.render_attachments(cx))
            .children(above)
            .child(
                div()
                    .px_3()
                    .pt_3()
                    .child(Textarea::new(&self.input).appearance(false).bg(palette.panel)),
            )
            .child(
                h_flex()
                    .px_2()
                    .pb_2()
                    .gap_1()
                    .child({
                        let chat = self.chat.clone();
                        Button::new("attach")
                            .ghost()
                            .small()
                            .icon(IconName::Paperclip)
                            .tooltip("Attach image")
                            .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.pick_images(cx)))
                    })
                    .child(div().flex_1())
                    .child(send),
            )
    }
}
