mod mention_navigation;
mod view;

use gpui_kit::component::input::{InputEvent, Paste, TextareaState};
use gpui_kit::{
    AnyElement, App, AppContext as _, ClipboardEntry, Context, Entity, FocusHandle, Focusable,
    SharedString, Subscription, Window,
};

use std::rc::Rc;

use crate::state::app_state::{AppState, ViewMode};
use crate::state::chat::{ChatEvent, ChatState, MessageContext};

const MAX_ROWS: usize = 14;
const DEFAULT_PLACEHOLDER: &str = "Ask stynx…";

#[derive(Clone)]
pub struct AgentHooks {
    pub context: ContextFn,
    pub above: AboveFn,
    pub placeholder: Rc<dyn Fn(&App) -> SharedString>,
}

pub type ContextFn = Rc<dyn Fn(&App) -> Option<MessageContext>>;
pub type AboveFn = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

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
        let input = build_input(window, cx);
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

    fn find_active_hooks(&self, cx: &App) -> Option<&AgentHooks> {
        self.hooks.as_ref().filter(|_| self.app.read(cx).view_mode() == ViewMode::Code)
    }

    pub fn refresh_placeholder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = match self.find_active_hooks(cx) {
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
        if let Some(path) = self.find_selected_mention(cx) {
            self.apply_mention(&path, window, cx);
            return;
        }
        let text = self.input.read(cx).value().to_string();
        let images = self.chat.update(cx, |chat, _| chat.take_attachments());
        if text.trim().is_empty() && images.is_empty() {
            return;
        }
        let context = self.find_active_hooks(cx).and_then(|hooks| (hooks.context)(cx));
        self.input.update(cx, |input, cx| input.set_value("", window, cx));
        self.chat.update(cx, |chat, cx| chat.send(text, images, context, cx));
    }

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
}

fn build_input(window: &mut Window, cx: &mut Context<Composer>) -> Entity<TextareaState> {
    cx.new(|cx| {
        TextareaState::new(window, cx)
            .auto_grow(1, MAX_ROWS)
            .submit_on_enter(true)
            .placeholder(DEFAULT_PLACEHOLDER)
    })
}

impl Focusable for Composer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}
