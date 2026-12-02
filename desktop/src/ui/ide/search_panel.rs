mod results;

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Task, Window, div, prelude::FluentBuilder as _, px,
};

use stynx_remote::workspace::search::{self, SearchFile, SearchQuery, SearchResult};
use crate::runtime;
use crate::state::ide::IdeState;
use crate::ui::theme::{self, Palette};

const DEBOUNCE: Duration = Duration::from_millis(250);

pub struct SearchPanel {
    ide: Entity<IdeState>,
    input: Entity<InputState>,
    case_sensitive: bool,
    regex: bool,
    result: Option<SearchResult>,
    error: Option<String>,
    busy: bool,
    _search: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl SearchPanel {
    pub fn new(ide: Entity<IdeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let subscriptions = vec![cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change | InputEvent::PressEnter { .. }) {
                this.run(cx);
            }
        })];
        Self {
            ide,
            input,
            case_sensitive: false,
            regex: false,
            result: None,
            error: None,
            busy: false,
            _search: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn run(&mut self, cx: &mut Context<Self>) {
        let query = self.input.read(cx).value().to_string();
        let Some(root) = self.ide.read(cx).root().cloned() else { return };
        if query.is_empty() {
            self._search = None;
            self.result = None;
            self.error = None;
            self.busy = false;
            cx.notify();
            return;
        }
        let (case_sensitive, regex) = (self.case_sensitive, self.regex);
        self.busy = true;
        cx.notify();
        self._search = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let found = runtime::run_blocking(move || search::search(&root, &SearchQuery { text: query, is_case_sensitive: case_sensitive, is_regex: regex })).await;
            this.update(cx, |panel, cx| {
                panel.busy = false;
                match found {
                    Ok(result) => {
                        panel.result = Some(result);
                        panel.error = None;
                    }
                    Err(error) => {
                        panel.result = None;
                        panel.error = Some(error);
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }
}

impl Render for SearchPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let files = self.result.as_ref().map(|result| result.files.clone()).unwrap_or_default();
        let options = self.render_options(cx);
        let summary = self.render_summary(&files, palette);
        let list = Self::render_results(files, palette, cx);

        v_flex()
            .size_full()
            .child(render_header(palette))
            .child(
                v_flex()
                    .gap_2()
                    .p_2()
                    .child(Input::new(&self.input).small().cleanable(true).suffix(options))
                    .when_some(summary, |column, summary| {
                        column.child(div().px_1().text_xs().text_color(palette.secondary).child(summary))
                    }),
            )
            .child(div().id("search-results").flex_1().min_h_0().overflow_y_scrollbar().child(list))
    }
}

impl SearchPanel {
    fn render_options(&self, cx: &Context<Self>) -> Div {
        h_flex()
            .gap_1()
            .child(
                Button::new("search-case")
                    .ghost()
                    .xsmall()
                    .icon(IconName::CaseSensitive)
                    .tooltip("Match Case")
                    .selected(self.case_sensitive)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.case_sensitive = !this.case_sensitive;
                        this.run(cx);
                    })),
            )
            .child(
                Button::new("search-regex")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Regex)
                    .tooltip("Use Regular Expression")
                    .selected(self.regex)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.regex = !this.regex;
                        this.run(cx);
                    })),
            )
    }

    fn render_summary(&self, files: &[SearchFile], palette: Palette) -> Option<AnyElement> {
        let truncated = self.result.as_ref().is_some_and(|result| result.truncated);
        let total: usize = files.iter().map(|file| file.matches.len()).sum();
        if self.busy {
            Some(h_flex().gap_2().child(Spinner::new().xsmall()).child("Searching…").into_any_element())
        } else if let Some(error) = &self.error {
            Some(div().text_color(palette.red).child(error.clone()).into_any_element())
        } else {
            self.result
                .as_ref()
                .map(|_| div().child(format_summary(total, files.len(), truncated)).into_any_element())
        }
    }
}

fn format_summary(total: usize, file_count: usize, is_truncated: bool) -> String {
    format!(
        "{total} result{} in {} file{}{}",
        if total == 1 { "" } else { "s" },
        file_count,
        if file_count == 1 { "" } else { "s" },
        if is_truncated { " (truncated)" } else { "" }
    )
}

fn render_header(palette: Palette) -> impl IntoElement {
    h_flex()
        .px_3()
        .h(px(36.))
        .border_b_1()
        .border_color(palette.separator)
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Search"))
}
