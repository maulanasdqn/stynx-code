pub mod composer;
pub mod feed;
pub mod prompts;

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::state::app_state::{AppState, ViewMode};
use crate::state::chat::ChatState;
use crate::ui::theme;
use composer::Composer;
use feed::{FeedUi, ToggleRow};
use prompts::PromptsView;

/// Extra rows after the feed: the prompt cards and the typing indicator.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Trailing {
    Prompts,
    Typing,
}

pub type EmptyRenderer = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// The transcript with its composer. The same view is shown full-width in
/// Chat mode and inside the agent panel in Code mode.
pub struct ChatView {
    chat: Entity<ChatState>,
    composer: Entity<Composer>,
    prompts: Entity<PromptsView>,
    feed_ui: Entity<FeedUi>,
    scroller: Entity<MessageScrollerState>,
    rows: usize,
    generation: u64,
    trailing: Vec<Trailing>,
    agent_empty: Option<EmptyRenderer>,
    app: Entity<AppState>,
    _subscriptions: Vec<Subscription>,
}

impl ChatView {
    pub fn new(
        app: Entity<AppState>,
        chat: Entity<ChatState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let composer = cx.new(|cx| Composer::new(app.clone(), chat.clone(), window, cx));
        let prompts = cx.new(|cx| PromptsView::new(chat.clone(), window, cx));
        let feed_ui = cx.new(|_| FeedUi::default());
        let scroller = cx.new(|cx| MessageScrollerState::new(0, cx));
        let subscriptions = vec![cx.observe(&chat, |this, _, cx| this.sync_rows(cx))];
        Self {
            chat,
            composer,
            prompts,
            feed_ui,
            scroller,
            rows: 0,
            generation: 0,
            trailing: Vec::new(),
            agent_empty: None,
            app,
            _subscriptions: subscriptions,
        }
    }

    pub fn composer(&self) -> &Entity<Composer> {
        &self.composer
    }

    /// The empty-state shown in the agent panel instead of the Chat one.
    pub fn set_agent_empty(&mut self, empty: EmptyRenderer) {
        self.agent_empty = Some(empty);
    }

    /// Keeps the virtual list's row count in step with the feed, and
    /// remeasures the rows whose height can still change while streaming.
    fn sync_rows(&mut self, cx: &mut Context<Self>) {
        let chat = self.chat.read(cx);
        let feed_len = chat.feed().len();
        let mut trailing = Vec::new();
        if chat.permission().is_some() || chat.question().is_some() {
            trailing.push(Trailing::Prompts);
        }
        if chat.awaiting_first_token() {
            trailing.push(Trailing::Typing);
        }
        let total = feed_len + trailing.len();
        let previous = self.rows;
        let generation = chat.generation();
        let replaced = generation != self.generation;
        self.generation = generation;
        self.scroller.update(cx, |scroller, cx| {
            if replaced || (total < previous && feed_len == 0) {
                scroller.reset(total, cx);
            } else if total < previous {
                scroller.splice(total..previous, 0, cx);
            } else if total > previous {
                scroller.append(total - previous, cx);
            }
            let tail_from = previous.min(total).saturating_sub(trailing.len() + 2);
            if total > 0 {
                scroller.remeasure_items(tail_from..total, cx);
            }
        });
        self.rows = total;
        self.trailing = trailing;
        cx.notify();
    }

    fn toggle_row(&self) -> ToggleRow {
        let feed_ui = self.feed_ui.clone();
        let scroller = self.scroller.clone();
        let chat = self.chat.clone();
        Rc::new(move |id, cx| {
            feed_ui.update(cx, |ui, cx| {
                if !ui.expanded.remove(&id) {
                    ui.expanded.insert(id);
                }
                cx.notify();
            });
            let index = chat.read(cx).feed().iter().position(|item| item.id == id);
            if let Some(index) = index {
                scroller.update(cx, |scroller, cx| {
                    scroller.remeasure_items(index..index + 1, cx);
                });
            }
        })
    }

    fn render_queue(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let queue = self.chat.read(cx).queue().to_vec();
        if queue.is_empty() {
            return None;
        }
        let palette = *theme::palette(cx);
        Some(
            v_flex()
                .mx_4()
                .mb_2()
                .p_2()
                .gap_1()
                .rounded(px(14.))
                .bg(palette.panel)
                .border_1()
                .border_color(palette.panel_edge)
                .child(
                    h_flex()
                        .gap_2()
                        .px_1()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.secondary)
                        .child("Queue")
                        .child(
                            div()
                                .px_1p5()
                                .rounded_full()
                                .bg(palette.accent_soft)
                                .text_color(palette.accent)
                                .child(queue.len().to_string()),
                        ),
                )
                .children(queue.iter().enumerate().map(|(index, queued)| {
                    let chat = self.chat.clone();
                    let text = if queued.text.is_empty() { "(image)".to_string() } else { queued.text.clone() };
                    h_flex()
                        .gap_2()
                        .px_1()
                        .child(div().flex_1().min_w_0().text_sm().truncate().child(text))
                        .child(
                            Button::new(SharedString::from(format!("dequeue-{index}")))
                                .ghost()
                                .xsmall()
                                .icon(IconName::X)
                                .tooltip("Remove")
                                .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.dequeue(index, cx))),
                        )
                })),
        )
    }
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let feed_len = self.chat.read(cx).feed().len();
        let streaming = self.chat.read(cx).is_streaming();
        let is_empty = self.rows == 0;
        let in_agent_panel = self.app.read(cx).view_mode() == ViewMode::Code;
        let surface = if in_agent_panel { palette.agent_surface } else { palette.text_bg };

        let chat = self.chat.clone();
        let feed_ui = self.feed_ui.clone();
        let prompts = self.prompts.clone();
        let trailing = self.trailing.clone();
        let toggle = self.toggle_row();
        let list = MessageScroller::new("transcript", self.scroller.clone(), move |index, _window, cx| {
            if index < feed_len {
                let Some(item) = chat.read(cx).feed().get(index).cloned() else {
                    return div().into_any_element();
                };
                let streaming_last = streaming && index + 1 == feed_len;
                return div()
                    .px_5()
                    .py_1p5()
                    .child(feed::render_item(&item, &feed_ui, toggle.clone(), streaming_last, cx))
                    .into_any_element();
            }
            match trailing.get(index - feed_len) {
                Some(Trailing::Prompts) => div().px_5().py_1p5().child(prompts.clone()).into_any_element(),
                Some(Trailing::Typing) => div()
                    .px_5()
                    .py_1p5()
                    .child(h_flex().child(feed::typing_indicator(*theme::palette(cx))))
                    .into_any_element(),
                None => div().into_any_element(),
            }
        })
        .with_bottom_fade(surface)
        .flex_1()
        .min_h_0();

        let empty = is_empty.then(|| match self.agent_empty.as_ref().filter(|_| in_agent_panel) {
            Some(render) => render(window, cx),
            None => default_empty(palette).into_any_element(),
        });

        v_flex()
            .size_full()
            .min_w_0()
            .bg(surface)
            .map(|column| match empty {
                Some(empty) => column.child(v_flex().flex_1().min_h_0().min_w_0().child(empty)),
                None => column.child(list),
            })
            .children(self.render_queue(cx))
            .child(div().px_4().pb_4().child(self.composer.clone()))
    }
}

fn default_empty(palette: theme::Palette) -> impl IntoElement {
    v_flex()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_2()
        .child(Icon::new(IconName::Sparkles).large().text_color(palette.accent))
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("What are we building?"))
        .child(
            div()
                .text_sm()
                .text_color(palette.secondary)
                .child("Ask Stynx to read, change, or explain code in this workspace."),
        )
}
