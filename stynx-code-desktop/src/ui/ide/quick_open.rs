use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Escape, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::state::fuzzy;
use crate::state::ide::{IdeState, name_of, parent_of};
use crate::ui::theme;

const LIMIT: usize = 50;

/// ⌘P: fuzzy file finder over the workspace index.
pub struct QuickOpenPalette {
    ide: Entity<IdeState>,
    input: Entity<InputState>,
    selected: usize,
    _subscriptions: Vec<Subscription>,
}

impl QuickOpenPalette {
    pub fn new(ide: Entity<IdeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Go to file…"));
        let subscriptions = vec![
            cx.observe(&ide, |_, _, cx| cx.notify()),
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.selected = 0;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.confirm(window, cx),
                _ => {}
            }),
        ];
        Self { ide, input, selected: 0, _subscriptions: subscriptions }
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn matches(&self, cx: &gpui_kit::App) -> Vec<String> {
        let index = self.ide.read(cx).file_index();
        let query = self.input.read(cx).value();
        fuzzy::filter(&query, &index, LIMIT).into_iter().cloned().collect()
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.set_value("", window, cx));
        self.selected = 0;
        self.ide.update(cx, |ide, cx| ide.set_quick_open(false, cx));
    }

    fn open(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
        self.ide.update(cx, |ide, cx| ide.open_file(path, window, cx));
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let matches = self.matches(cx);
        if let Some(path) = matches.get(self.selected.min(matches.len().saturating_sub(1))).cloned() {
            self.open(path, window, cx);
        }
    }
}

impl Render for QuickOpenPalette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let mono = cx.theme().mono_font_family.clone();
        let matches = self.matches(cx);
        let indexing = self.ide.read(cx).file_index().is_empty();
        let selected = self.selected.min(matches.len().saturating_sub(1));

        div()
            .id("quick-open-overlay")
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .pt(px(72.))
            .bg(palette.text_bg.opacity(0.35))
            .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(|this, _, window, cx| this.dismiss(window, cx)))
            .child(
                v_flex()
                    .id("quick-open")
                    .key_context("QuickOpen")
                    .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                        this.selected = this.selected.saturating_sub(1);
                        cx.notify();
                    }))
                    .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                        this.selected += 1;
                        cx.notify();
                    }))
                    .capture_action(cx.listener(|this, _: &Escape, window, cx| this.dismiss(window, cx)))
                    .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .w(px(560.))
                    .max_h(px(440.))
                    .rounded(px(14.))
                    .bg(palette.panel)
                    .border_1()
                    .border_color(palette.panel_edge)
                    .shadow_lg()
                    .overflow_hidden()
                    .child(div().p_2().child(Input::new(&self.input).cleanable(true)))
                    .child(
                        v_flex()
                            .id("quick-open-results")
                            .overflow_y_scroll()
                            .px_1()
                            .pb_1()
                            .when(matches.is_empty(), |list| {
                                list.child(
                                    div()
                                        .px_3()
                                        .py_2()
                                        .text_sm()
                                        .text_color(palette.secondary)
                                        .child(if indexing { "Indexing files…" } else { "No matching files" }),
                                )
                            })
                            .children(matches.into_iter().enumerate().map(|(index, path)| {
                                let dir = parent_of(&path).to_string();
                                let name = name_of(&path).to_string();
                                h_flex()
                                    .id(SharedString::from(format!("qo-{path}")))
                                    .gap_2()
                                    .px_3()
                                    .py_1()
                                    .rounded(px(8.))
                                    .cursor_pointer()
                                    .when(index == selected, |row| row.bg(palette.accent_soft))
                                    .hover(move |style| style.bg(palette.hover))
                                    .on_click(cx.listener(move |this, _, window, cx| this.open(path.clone(), window, cx)))
                                    .child(Icon::new(IconName::File).xsmall().text_color(palette.secondary))
                                    .child(div().text_sm().child(name))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(palette.tertiary)
                                            .child(dir),
                                    )
                            })),
                    ),
            )
    }
}
