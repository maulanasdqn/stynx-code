use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::Diff;
use gpui_kit::component::input::{Editor, Position};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::state::ide::{IdeEvent, IdeState, TabContent, name_of};
use crate::ui::dialogs::confirm_destructive;
use crate::ui::theme::{self, Palette};

/// Editor tabs over the active document, diff, or file placeholder.
pub struct EditorArea {
    ide: Entity<IdeState>,
    _subscriptions: Vec<Subscription>,
}

impl EditorArea {
    pub fn new(ide: Entity<IdeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![
            cx.observe(&ide, |_, _, cx| cx.notify()),
            cx.subscribe_in(&ide, window, |this, _, event: &IdeEvent, window, cx| {
                if let IdeEvent::Reveal { path, line, column } = event {
                    this.reveal(path, *line, *column, window, cx);
                }
            }),
        ];
        Self { ide, _subscriptions: subscriptions }
    }

    /// Moves the caret of `path`'s editor to the 1-based `line`:`column`.
    fn reveal(&mut self, path: &str, line: u32, column: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.ide.read(cx).document(path).map(|document| document.editor.clone()) else {
            return;
        };
        let position = Position::new(line.saturating_sub(1), column.saturating_sub(1));
        editor.update(cx, |editor, cx| {
            editor.unfold_at(position, cx);
            editor.set_cursor_position(position, window, cx);
        });
    }

    fn close(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.ide.update(cx, |ide, cx| ide.close_tab(&key, cx)) {
            return;
        }
        let ide = self.ide.clone();
        confirm_destructive(
            window,
            cx,
            &format!("Close \"{}\"?", name_of(&key)),
            "Your unsaved changes will be lost.",
            "Discard",
            move |cx| ide.update(cx, |ide, cx| ide.remove_tab(&key, cx)),
        );
    }

    fn render_tabs(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let ide = self.ide.read(cx);
        let active = ide.active_key().map(str::to_string);
        let tabs: Vec<(String, String, bool, bool, bool)> = ide
            .tabs()
            .iter()
            .map(|tab| {
                let is_diff = matches!(tab.content, TabContent::Diff(_));
                (tab.key.clone(), tab.name.clone(), tab.dirty, tab.conflict, is_diff)
            })
            .collect();
        h_flex()
            .id("editor-tabs")
            .h(px(34.))
            .flex_shrink_0()
            .overflow_x_scroll()
            .bg(palette.panel)
            .border_b_1()
            .border_color(palette.separator)
            .children(tabs.into_iter().map(|(key, name, dirty, conflict, is_diff)| {
                let is_active = active.as_deref() == Some(key.as_str());
                let select_key = key.clone();
                let close_key = key.clone();
                h_flex()
                    .id(SharedString::from(format!("tab-{key}")))
                    .h_full()
                    .gap_1p5()
                    .pl_3()
                    .pr_1()
                    .flex_shrink_0()
                    .border_r_1()
                    .border_color(palette.separator)
                    .cursor_pointer()
                    .when(is_active, |tab| tab.bg(palette.text_bg))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ide.update(cx, |ide, cx| ide.set_active(&select_key, cx))
                    }))
                    .child(
                        Icon::new(if is_diff { IconName::Diff } else { IconName::File })
                            .xsmall()
                            .text_color(if conflict { palette.orange } else { palette.secondary }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(if is_active { palette.label } else { palette.secondary })
                            .child(name),
                    )
                    .when(dirty, |tab| tab.child(div().size(px(6.)).rounded_full().bg(palette.secondary)))
                    .child(
                        Button::new(SharedString::from(format!("tab-close-{key}")))
                            .ghost()
                            .xsmall()
                            .icon(IconName::X)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.close(close_key.clone(), window, cx)
                            })),
                    )
            }))
    }

    fn render_conflict(&self, path: String, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let (disk_path, mine_path) = (path.clone(), path);
        h_flex()
            .gap_2()
            .px_3()
            .py_2()
            .bg(palette.orange.opacity(0.12))
            .border_b_1()
            .border_color(palette.orange.opacity(0.4))
            .child(Icon::new(IconName::TriangleAlert).small().text_color(palette.orange))
            .child(div().flex_1().text_sm().child("This file changed on disk. Your edits haven't been saved."))
            .child(
                Button::new("conflict-disk")
                    .small()
                    .label("Load from Disk")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let path = disk_path.clone();
                        this.ide.update(cx, |ide, cx| ide.resolve_conflict(path, false, cx))
                    })),
            )
            .child(
                Button::new("conflict-mine")
                    .small()
                    .primary()
                    .label("Keep Mine")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let path = mine_path.clone();
                        this.ide.update(cx, |ide, cx| ide.resolve_conflict(path, true, cx))
                    })),
            )
    }

    fn placeholder(icon: IconName, title: String, hint: Option<&'static str>, palette: Palette) -> AnyElement {
        v_flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_2()
            .child(Icon::new(icon).large().text_color(palette.tertiary))
            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(palette.secondary).child(title))
            .when_some(hint, |column, hint| column.child(div().text_sm().text_color(palette.tertiary).child(hint)))
            .into_any_element()
    }
}

impl Render for EditorArea {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let ide = self.ide.read(cx);
        let has_tabs = !ide.tabs().is_empty();
        let active = ide.active_tab();
        let conflict = active.filter(|tab| tab.conflict).map(|tab| tab.path.clone());
        let body: AnyElement = match active.map(|tab| (&tab.content, tab.name.clone())) {
            None => v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_3()
                .child(Icon::new(IconName::CodeXml).large().text_color(palette.tertiary))
                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(palette.secondary).child("No file open"))
                .child({
                    let ide = self.ide.clone();
                    Button::new("go-to-file")
                        .small()
                        .label("Go to File…  ⌘P")
                        .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.set_quick_open(true, cx)))
                })
                .into_any_element(),
            Some((TabContent::Text(document), _)) => div()
                .flex_1()
                .min_h_0()
                .child(Editor::new(&document.editor).bordered(false).h_full())
                .into_any_element(),
            Some((TabContent::Diff(state), _)) => {
                div().flex_1().min_h_0().child(Diff::new(state)).into_any_element()
            }
            Some((TabContent::Binary, name)) => {
                Self::placeholder(IconName::File, name, Some("Binary file — not shown in the editor."), palette)
            }
            Some((TabContent::Large, name)) => {
                Self::placeholder(IconName::File, name, Some("File is larger than 5 MB."), palette)
            }
        };

        v_flex()
            .flex_1()
            .min_h_0()
            .when(has_tabs, |column| column.child(self.render_tabs(palette, cx)))
            .when_some(conflict, |column, path| column.child(self.render_conflict(path, palette, cx)))
            .child(body)
    }
}
