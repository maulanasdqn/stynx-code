use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::{TerminalPanel, TerminalPanelEvent, TerminalTab};
use crate::ui::TooltipText as _;
use crate::ui::theme::{self, Palette};

pub(crate) struct TabLook {
    pub key: SharedString,
    pub label: String,
    pub title: Option<String>,
    pub is_active: bool,
    pub is_exited: bool,
    pub palette: Palette,
}

pub(crate) fn render_terminal_tab(
    look: TabLook,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let palette = look.palette;
    h_flex()
        .id(SharedString::from(format!("terminal-tab-{}", look.key)))
        .flex_shrink_0()
        .gap(px(5.))
        .h(px(24.))
        .pl(px(9.))
        .pr(px(6.))
        .rounded_full()
        .text_xs()
        .whitespace_nowrap()
        .cursor_pointer()
        .text_color(if look.is_active { palette.label } else { palette.secondary })
        .when(look.is_active, |tab| tab.bg(palette.quaternary))
        .hover(move |style| style.bg(palette.hover))
        .when(look.is_exited, |tab| tab.opacity(0.55))
        .when_some(look.title, |tab, title| tab.with_tooltip(title))
        .on_click(on_select)
        .child(Icon::new(IconName::Terminal).with_size(px(11.)))
        .child(look.label)
        .child(
            div()
                .id(SharedString::from(format!("terminal-close-{}", look.key)))
                .flex()
                .p(px(3.))
                .rounded_full()
                .hover(move |style| style.bg(palette.hover))
                .child(Icon::new(IconName::X).with_size(px(8.)))
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_close(event, window, cx);
                }),
        )
}

impl TerminalPanel {
    fn render_tab(&self, tab: &TerminalTab, is_active: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let view = tab.view.read(cx);
        let id = tab.id;
        let look = TabLook {
            key: id.to_string().into(),
            label: format!("{} {}", self.shell_name, tab.number),
            title: view.title().map(str::to_string),
            is_active,
            is_exited: view.exited(),
            palette,
        };
        render_terminal_tab(
            look,
            cx.listener(move |this, _, window, cx| this.select(id, window, cx)),
            cx.listener(move |this, _, window, cx| this.close(id, window, cx)),
        )
    }
}

impl Render for TerminalPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| self.render_tab(tab, index == self.active, cx).into_any_element())
            .collect();
        let header = h_flex()
            .h(px(34.))
            .flex_shrink_0()
            .gap_2()
            .pl(px(14.))
            .pr_2()
            .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(palette.secondary).child("TERMINAL"))
            .child(h_flex().id("terminal-tabs").min_w_0().gap_1().overflow_x_scroll().children(tabs))
            .child(div().flex_1())
            .child(
                Button::new("terminal-new")
                    .ghost()
                    .small()
                    .icon(IconName::Plus)
                    .tooltip("New Terminal")
                    .on_click(cx.listener(|this, _, window, cx| this.open_new(window, cx))),
            )
            .child(
                Button::new("terminal-hide")
                    .ghost()
                    .small()
                    .icon(IconName::ChevronDown)
                    .tooltip("Hide Panel (⌘`)")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(TerminalPanelEvent::Hide))),
            );
        let active = self.tabs.get(self.active).map(|tab| tab.view.clone());
        v_flex().size_full().min_h_0().child(header).child(div().flex_1().min_h_0().children(active))
    }
}
