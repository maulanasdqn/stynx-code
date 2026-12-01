use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::{TerminalPanel, TerminalPanelEvent, TerminalTab};
use crate::ui::TooltipText as _;
use crate::ui::theme::{self, Palette};

impl TerminalPanel {
    fn render_tab(
        &self,
        tab: &TerminalTab,
        active: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let view = tab.view.read(cx);
        let id = tab.id;
        h_flex()
            .id(("terminal-tab", id))
            .flex_shrink_0()
            .gap(px(5.))
            .h(px(24.))
            .pl(px(9.))
            .pr(px(6.))
            .rounded_full()
            .text_xs()
            .whitespace_nowrap()
            .cursor_pointer()
            .text_color(if active { palette.label } else { palette.secondary })
            .when(active, |tab| tab.bg(palette.quaternary))
            .hover(move |style| style.bg(palette.hover))
            .when(view.exited(), |tab| tab.opacity(0.55))
            .when_some(view.title().map(str::to_string), |tab, title| tab.with_tooltip(title))
            .on_click(cx.listener(move |this, _, window, cx| this.select(id, window, cx)))
            .child(Icon::new(IconName::Terminal).with_size(px(11.)))
            .child(format!("{} {}", self.shell_name, tab.number))
            .child(Self::render_close_button(id, palette, cx))
    }

    fn render_close_button(id: u32, palette: Palette, cx: &Context<Self>) -> impl IntoElement {
        div()
            .id(("terminal-close", id))
            .flex()
            .p(px(3.))
            .rounded_full()
            .hover(move |style| style.bg(palette.hover))
            .child(Icon::new(IconName::X).with_size(px(8.)))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.close(id, window, cx);
            }))
    }
}

impl Render for TerminalPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| self.render_tab(tab, index == self.active, palette, cx).into_any_element())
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
