//! Extensions panel: language servers and the MCP marketplace.

mod install_dialog;
mod mcp;
mod servers;

use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, EventEmitter, FontWeight, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div,
};

use crate::ui::theme;
use mcp::McpTab;
use servers::{ServersEvent, ServersTab};

pub enum ExtensionsEvent {
    /// A language server was installed or removed; restart it.
    LanguageServerChanged { id: String },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Servers,
    Mcp,
}

pub struct ExtensionsPanel {
    section: Section,
    servers: Entity<ServersTab>,
    mcp: Entity<McpTab>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ExtensionsEvent> for ExtensionsPanel {}

impl ExtensionsPanel {
    pub fn new(workspace: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let servers = cx.new(|cx| ServersTab::new(window, cx));
        let mcp = cx.new(|cx| McpTab::new(workspace, window, cx));
        let subscriptions = vec![cx.subscribe(&servers, |_, _, event: &ServersEvent, cx| match event {
            ServersEvent::Changed { id } => cx.emit(ExtensionsEvent::LanguageServerChanged { id: id.clone() }),
        })];
        Self { section: Section::Servers, servers, mcp, _subscriptions: subscriptions }
    }

    pub fn set_workspace(&mut self, workspace: Option<PathBuf>, cx: &mut Context<Self>) {
        self.mcp.update(cx, |mcp, cx| mcp.set_workspace(workspace, cx));
    }

    fn select(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        if section == Section::Mcp {
            self.mcp.update(cx, |mcp, cx| mcp.activate(cx));
        }
        cx.notify();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        match self.section {
            Section::Servers => self.servers.update(cx, |servers, cx| servers.refresh(cx)),
            Section::Mcp => self.mcp.update(cx, |mcp, cx| mcp.refresh(cx)),
        }
    }
}

impl Render for ExtensionsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let body: AnyElement = match self.section {
            Section::Servers => self.servers.clone().into_any_element(),
            Section::Mcp => self.mcp.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .gap_1()
                    .pl_3()
                    .pr_2()
                    .pt_2()
                    .pb_1()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.secondary)
                            .child("Extensions"),
                    )
                    .child(
                        Button::new("extensions-refresh")
                            .ghost()
                            .xsmall()
                            .icon(IconName::RefreshCw)
                            .tooltip("Refresh")
                            .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
                    ),
            )
            .child(
                div().px_3().pb_2().child(
                    TabBar::new("extensions-sections")
                        .segmented()
                        .small()
                        .w_full()
                        .selected_index(match self.section {
                            Section::Servers => 0,
                            Section::Mcp => 1,
                        })
                        .child(Tab::new().label("LSP").flex_1())
                        .child(Tab::new().label("MCP").flex_1())
                        .on_click(cx.listener(|this, index: &usize, _, cx| {
                            this.select(if *index == 0 { Section::Servers } else { Section::Mcp }, cx)
                        })),
                ),
            )
            .child(div().flex_1().min_h_0().child(body))
    }
}
