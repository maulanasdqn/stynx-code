use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::EditorArea;
use crate::state::ide::{IdeState, TabContent, extract_name};
use crate::ui::dialogs::confirm_destructive;
use crate::ui::theme::Palette;

impl EditorArea {
    fn close(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.ide.update(cx, |ide, cx| ide.close_tab(&key, cx)) {
            return;
        }
        let ide = self.ide.clone();
        confirm_destructive(
            window,
            cx,
            &format!("Close \"{}\"?", extract_name(&key)),
            "Your unsaved changes will be lost.",
            "Discard",
            move |cx| ide.update(cx, |ide, cx| ide.remove_tab(&key, cx)),
        );
    }

    pub(super) fn render_tabs(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let ide = self.ide.read(cx);
        let active = ide.active_key().map(str::to_string);
        let tabs = list_tabs(ide);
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
                    .child(render_tab_icon(is_diff, conflict, palette))
                    .child(render_tab_label(name, is_active, palette))
                    .when(dirty, |tab| tab.child(div().size(px(6.)).rounded_full().bg(palette.secondary)))
                    .child(Self::render_close_button(&key, cx))
            }))
    }

    fn render_close_button(key: &str, cx: &Context<Self>) -> impl IntoElement {
        let close_key = key.to_string();
        Button::new(SharedString::from(format!("tab-close-{key}")))
            .ghost()
            .xsmall()
            .icon(IconName::X)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.close(close_key.clone(), window, cx)
            }))
    }
}

fn list_tabs(ide: &IdeState) -> Vec<(String, String, bool, bool, bool)> {
    ide.tabs()
        .iter()
        .map(|tab| {
            let is_diff = matches!(tab.content, TabContent::Diff(_));
            (tab.key.clone(), tab.name.clone(), tab.dirty, tab.conflict, is_diff)
        })
        .collect()
}

fn render_tab_icon(is_diff: bool, has_conflict: bool, palette: Palette) -> impl IntoElement {
    Icon::new(if is_diff { IconName::Diff } else { IconName::File })
        .xsmall()
        .text_color(if has_conflict { palette.orange } else { palette.secondary })
}

fn render_tab_label(name: String, is_active: bool, palette: Palette) -> impl IntoElement {
    div()
        .text_sm()
        .text_color(if is_active { palette.label } else { palette.secondary })
        .child(name)
}
