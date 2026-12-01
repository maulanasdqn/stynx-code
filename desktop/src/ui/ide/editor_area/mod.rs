mod tabs;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::Diff;
use gpui_kit::component::input::{Editor, Position};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render, Styled as _, Subscription,
    Window, div, prelude::FluentBuilder as _,
};

use crate::state::ide::{IdeEvent, IdeState, TabContent};
use crate::ui::theme::{self, Palette};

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

    fn reveal(&mut self, path: &str, line: u32, column: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.ide.read(cx).find_document(path).map(|document| document.editor.clone()) else {
            return;
        };
        let position = Position::new(line.saturating_sub(1), column.saturating_sub(1));
        editor.update(cx, |editor, cx| {
            editor.unfold_at(position, cx);
            editor.set_cursor_position(position, window, cx);
        });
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

    fn render_empty(&self, palette: Palette) -> AnyElement {
        let ide = self.ide.clone();
        v_flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_3()
            .child(Icon::new(IconName::CodeXml).large().text_color(palette.tertiary))
            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(palette.secondary).child("No file open"))
            .child(
                Button::new("go-to-file")
                    .small()
                    .label("Go to File…  ⌘P")
                    .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.set_quick_open(true, cx))),
            )
            .into_any_element()
    }

    fn render_placeholder(icon: IconName, title: String, hint: Option<&'static str>, palette: Palette) -> AnyElement {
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
        let palette = *theme::get_palette(cx);
        let ide = self.ide.read(cx);
        let has_tabs = !ide.tabs().is_empty();
        let active = ide.active_tab();
        let conflict = active.filter(|tab| tab.conflict).map(|tab| tab.path.clone());
        let body: AnyElement = match active.map(|tab| (&tab.content, tab.name.clone())) {
            None => self.render_empty(palette),
            Some((TabContent::Text(document), _)) => div()
                .flex_1()
                .min_h_0()
                .child(Editor::new(&document.editor).bordered(false).h_full())
                .into_any_element(),
            Some((TabContent::Diff(state), _)) => {
                div().flex_1().min_h_0().child(Diff::new(state)).into_any_element()
            }
            Some((TabContent::Binary, name)) => {
                Self::render_placeholder(IconName::File, name, Some("Binary file — not shown in the editor."), palette)
            }
            Some((TabContent::Large, name)) => {
                Self::render_placeholder(IconName::File, name, Some("File is larger than 5 MB."), palette)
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
