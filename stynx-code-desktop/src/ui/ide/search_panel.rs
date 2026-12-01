use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, Window, div, prelude::FluentBuilder as _, px,
};

use crate::application::workspace::search::{self, SearchResult};
use crate::runtime;
use crate::state::ide::{IdeState, name_of};
use crate::ui::theme;

const DEBOUNCE: Duration = Duration::from_millis(250);

/// ⌘⇧F: search across files, with case and regex options.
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

    /// Debounced; a newer query replaces the pending task.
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
            let found = runtime::blocking(move || search::search(&root, &query, case_sensitive, regex)).await;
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
        let palette = *theme::palette(cx);
        let mono = cx.theme().mono_font_family.clone();
        let files = self.result.as_ref().map(|result| result.files.clone()).unwrap_or_default();
        let truncated = self.result.as_ref().is_some_and(|result| result.truncated);
        let total: usize = files.iter().map(|file| file.matches.len()).sum();

        let options = h_flex()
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
            );

        let summary = if self.busy {
            Some(h_flex().gap_2().child(Spinner::new().xsmall()).child("Searching…").into_any_element())
        } else if let Some(error) = &self.error {
            Some(div().text_color(palette.red).child(error.clone()).into_any_element())
        } else {
            self.result.as_ref().map(|_| {
                div()
                    .child(format!(
                        "{total} result{} in {} file{}{}",
                        if total == 1 { "" } else { "s" },
                        files.len(),
                        if files.len() == 1 { "" } else { "s" },
                        if truncated { " (truncated)" } else { "" }
                    ))
                    .into_any_element()
            })
        };

        let list = v_flex().children(files.into_iter().map(|file| {
            let path = file.path.clone();
            v_flex()
                .pb_1()
                .child(
                    h_flex()
                        .gap_1p5()
                        .px_3()
                        .py_1()
                        .child(Icon::new(IconName::File).xsmall().text_color(palette.secondary))
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(name_of(&path).to_string()))
                        .child(div().flex_1().min_w_0().truncate().text_xs().text_color(palette.tertiary).child(path.clone()))
                        .child(div().text_xs().text_color(palette.secondary).child(file.matches.len().to_string())),
                )
                .children(file.matches.into_iter().map(|found| {
                    let open_path = path.clone();
                    let (line, column) = (found.line as u32, found.column as u32);
                    h_flex()
                        .id(SharedString::from(format!("match-{path}-{}-{}", found.line, found.column)))
                        .gap_2()
                        .pl_7()
                        .pr_3()
                        .py_0p5()
                        .cursor_pointer()
                        .hover(move |style| style.bg(palette.hover))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let path = open_path.clone();
                            this.ide.update(cx, |ide, cx| ide.open_file_at(path, Some((line, column)), window, cx))
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .font_family(mono.clone())
                                .child(found.preview.trim().to_string()),
                        )
                        .child(div().text_xs().text_color(palette.tertiary).child(format!("{}", found.line)))
                }))
        }));

        v_flex()
            .size_full()
            .child(
                h_flex()
                    .px_3()
                    .h(px(36.))
                    .border_b_1()
                    .border_color(palette.separator)
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Search")),
            )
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
