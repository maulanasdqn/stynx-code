use gpui_kit::component::resizable::{ResizablePanelGroup, h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::{IdeWorkspace, status_bar};
use crate::state::ide::SidePanel;
use crate::ui::actions::*;
use crate::ui::theme::{self, Palette};

impl IdeWorkspace {
    fn render_side_panel(&self, panel: SidePanel) -> gpui_kit::AnyElement {
        match panel {
            SidePanel::Explorer => self.explorer.clone().into_any_element(),
            SidePanel::Search => self.search.clone().into_any_element(),
            SidePanel::Git => self.git.clone().into_any_element(),
            SidePanel::Problems => self.problems.clone().into_any_element(),
            SidePanel::Interns => self.interns.clone().into_any_element(),
            SidePanel::Extensions => self.extensions.clone().into_any_element(),
        }
    }
}

fn render_card(palette: Palette) -> gpui_kit::Div {
    v_flex()
        .size_full()
        .rounded(px(14.))
        .bg(palette.panel)
        .border_1()
        .border_color(palette.panel_edge)
        .overflow_hidden()
}

struct PanelLayout {
    palette: Palette,
    side: Option<SidePanel>,
    is_terminal_visible: bool,
    is_agent_visible: bool,
}

impl Render for IdeWorkspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let ide = self.ide.read(cx);
        let layout = PanelLayout {
            palette,
            side: ide.side_panel(),
            is_terminal_visible: ide.terminal_visible(),
            is_agent_visible: ide.agent_visible(),
        };
        let quick_open = ide.quick_open_visible();

        let center = self.render_center(&layout, cx);
        let row = self.render_row(&layout, center);

        h_flex()
            .id("ide")
            .key_context("Ide")
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .items_stretch()
            .pb_2()
            .pr_2()
            .map(|root| Self::register_actions(root, cx))
            .child(self.render_rail(palette, cx))
            .child(div().flex_1().min_w_0().h_full().child(row))
            .when(quick_open, |root| {
                let quick = self.quick_open.clone();
                window.defer(cx, move |window, cx| quick.update(cx, |quick, cx| quick.focus(window, cx)));
                root.child(self.quick_open.clone())
            })
    }
}

impl IdeWorkspace {
    fn render_center(&self, layout: &PanelLayout, cx: &mut Context<Self>) -> ResizablePanelGroup {
        let palette = layout.palette;
        v_resizable("ide-center")
            .child(
                resizable_panel().child(
                    render_card(palette)
                        .bg(palette.text_bg)
                        .child(self.editor.clone())
                        .child(status_bar::render(&self.ide, cx)),
                ),
            )
            .child(
                resizable_panel()
                    .visible(layout.is_terminal_visible)
                    .size(px(260.))
                    .size_range(px(120.)..px(640.))
                    .child(div().size_full().pt_2().child(render_card(palette).child(self.terminal.clone()))),
            )
    }

    fn render_row(&self, layout: &PanelLayout, center: ResizablePanelGroup) -> ResizablePanelGroup {
        let mut row = h_resizable("ide-row");
        if let Some(panel) = layout.side {
            row = row.child(
                resizable_panel()
                    .size(px(260.))
                    .size_range(px(180.)..px(480.))
                    .child(div().size_full().pr_2().child(render_card(layout.palette).child(self.render_side_panel(panel)))),
            );
        }
        row = row.child(resizable_panel().child(center));
        if layout.is_agent_visible {
            row = row.child(
                resizable_panel()
                    .size(px(380.))
                    .size_range(px(320.)..px(640.))
                    .child(div().size_full().pl_2().child(self.agent.clone())),
            );
        }
        row
    }

    fn register_actions<E: InteractiveElement>(element: E, cx: &Context<Self>) -> E {
        element
            .on_action(cx.listener(|this, _: &SaveFile, _, cx| this.ide.update(cx, |ide, cx| ide.save_active(cx))))
            .on_action(cx.listener(|this, _: &QuickOpen, _, cx| {
                this.ide.update(cx, |ide, cx| ide.set_quick_open(true, cx))
            }))
            .on_action(cx.listener(|this, _: &FindInFiles, window, cx| {
                this.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Search, cx));
                this.search.update(cx, |search, cx| search.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &ToggleTerminal, window, cx| this.toggle_terminal(window, cx)))
            .on_action(cx.listener(|this, _: &AskAgent, window, cx| {
                this.agent.update(cx, |agent, cx| agent.ask(None, window, cx))
            }))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| this.close_active_tab(window, cx)))
            .on_action(cx.listener(|this, _: &GoToSymbol, window, cx| {
                this._lsp.update(cx, |lsp, cx| lsp.show_document_symbols(window, cx))
            }))
            .on_action(cx.listener(|this, _: &FormatDocument, window, cx| {
                this._lsp.update(cx, |lsp, cx| lsp.format_active(window, cx))
            }))
    }
}
