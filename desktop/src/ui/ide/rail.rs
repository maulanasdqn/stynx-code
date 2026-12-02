use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Selectable as _, v_flex};
use gpui_kit::{
    Context, IntoElement, ParentElement as _, SharedString, Styled as _, div, prelude::FluentBuilder as _, px,
};

use super::IdeWorkspace;
use crate::state::ide::{IdeState, SidePanel};
use crate::ui::theme::Palette;

const RAIL_MARK_SIZE: f32 = 18.;

impl IdeWorkspace {
    pub(super) fn render_rail(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let ide = self.ide.read(cx);
        let active = ide.side_panel();
        let terminal_visible = ide.terminal_visible();
        let agent_visible = ide.agent_visible();
        let panels = list_panels(ide);
        v_flex()
            .w(px(44.))
            .flex_shrink_0()
            .items_center()
            .gap_1()
            .py_2()
            .children(panels.into_iter().map(|(panel, icon, label, count)| {
                let ide = self.ide.clone();
                div()
                    .relative()
                    .child(
                        Button::new(SharedString::from(format!("rail-{label}")))
                            .ghost()
                            .icon(icon)
                            .tooltip(label)
                            .selected(active == Some(panel))
                            .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.toggle_side_panel(panel, cx))),
                    )
                    .when(count > 0, |item| item.child(render_count_badge(panel, count, palette)))
            }))
            .child(Self::render_terminal_button(terminal_visible, cx))
            .child(div().flex_1())
            .child(self.render_agent_button(agent_visible))
    }

    fn render_terminal_button(is_visible: bool, cx: &Context<Self>) -> impl IntoElement {
        Button::new("rail-terminal")
            .ghost()
            .icon(IconName::SquareTerminal)
            .tooltip("Terminal (⌘`)")
            .selected(is_visible)
            .on_click(cx.listener(|this, _, window, cx| this.toggle_terminal(window, cx)))
    }

    fn render_agent_button(&self, is_visible: bool) -> impl IntoElement {
        let ide = self.ide.clone();
        Button::new("rail-agent")
            .ghost()
            .child(crate::ui::brand::render_mark(RAIL_MARK_SIZE))
            .tooltip("Stynx Agent (⌘L)")
            .selected(is_visible)
            .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.set_agent_visible(!is_visible, cx)))
    }
}

fn list_panels(ide: &IdeState) -> [(SidePanel, IconName, &'static str, usize); 6] {
    let git_count = ide.git_change_count();
    let error_count = ide.error_count();
    [
        (SidePanel::Explorer, IconName::FolderTree, "Explorer", 0),
        (SidePanel::Search, IconName::Search, "Search (⌘⇧F)", 0),
        (SidePanel::Git, IconName::GitBranch, "Source Control", git_count),
        (SidePanel::Problems, IconName::TriangleAlert, "Problems", error_count),
        (SidePanel::Interns, IconName::Users, "Interns", 0),
        (SidePanel::Extensions, IconName::Puzzle, "Extensions", 0),
    ]
}

fn render_count_badge(panel: SidePanel, count: usize, palette: Palette) -> impl IntoElement {
    div()
        .absolute()
        .top(px(-3.))
        .right(px(-5.))
        .px(px(3.))
        .rounded_full()
        .text_size(px(8.))
        .bg(if panel == SidePanel::Problems { palette.red } else { palette.accent })
        .text_color(gpui_kit::white())
        .child(if count > 99 { "99+".to_string() } else { count.to_string() })
}
