pub mod composer;
pub mod feed;
pub mod prompts;
mod queue;
mod transcript_rows;

use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, Hsla, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};

use crate::state::app_state::{AppState, ViewMode, extract_last_component};
use crate::state::chat::{ChatState, RemoteAgent};
use crate::ui::theme;
use composer::Composer;
use feed::FeedUi;
use prompts::PromptsView;

const EMPTY_MARK_SIZE: f32 = 56.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Trailing {
    Prompts,
    Typing,
}

pub type EmptyRenderer = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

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

    pub fn set_agent_empty(&mut self, empty: EmptyRenderer) {
        self.agent_empty = Some(empty);
    }

    fn render_transcript(&self, surface: Hsla, cx: &App) -> MessageScroller {
        let feed_len = self.chat.read(cx).feed().len();
        let streaming = self.chat.read(cx).is_streaming();
        let chat = self.chat.clone();
        let feed_ui = self.feed_ui.clone();
        let prompts = self.prompts.clone();
        let trailing = self.trailing.clone();
        let toggle = self.toggle_row();
        MessageScroller::new("transcript", self.scroller.clone(), move |index, _window, cx| {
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
            render_trailing_row(trailing.get(index - feed_len), &prompts, cx)
        })
        .with_bottom_fade(surface)
        .flex_1()
        .min_h_0()
    }
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let is_empty = self.rows == 0;
        let in_agent_panel = self.app.read(cx).view_mode() == ViewMode::Code;
        let surface = if in_agent_panel { palette.agent_surface } else { palette.text_bg };
        let list = self.render_transcript(surface, cx);

        let empty = is_empty.then(|| match self.agent_empty.as_ref().filter(|_| in_agent_panel) {
            Some(render) => render(window, cx),
            None => render_default_empty(palette, format_empty_note(self.chat.read(cx).remote())).into_any_element(),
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

fn render_trailing_row(trailing: Option<&Trailing>, prompts: &Entity<PromptsView>, cx: &App) -> AnyElement {
    match trailing {
        Some(Trailing::Prompts) => div().px_5().py_1p5().child(prompts.clone()).into_any_element(),
        Some(Trailing::Typing) => div()
            .px_5()
            .py_1p5()
            .child(h_flex().child(feed::render_typing_indicator(*theme::get_palette(cx))))
            .into_any_element(),
        None => div().into_any_element(),
    }
}

fn format_empty_note(remote: Option<&RemoteAgent>) -> String {
    match remote {
        Some(agent) => format!(
            "Ask the agent on {} to read, change, or explain code in {}.",
            agent.machine,
            extract_last_component(&agent.workspace)
        ),
        None => "Ask Stynx to read, change, or explain code in this workspace.".to_string(),
    }
}

fn render_default_empty(palette: theme::Palette, note: String) -> impl IntoElement {
    v_flex()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_2()
        .child(crate::ui::brand::render_mark(EMPTY_MARK_SIZE))
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("What are we building?"))
        .child(
            div()
                .text_sm()
                .text_color(palette.secondary)
                .child(note),
        )
}
