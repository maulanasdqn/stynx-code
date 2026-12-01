mod actions;
mod installed;
mod listing;

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::domain::ide_mcp::{McpInstalled, McpListing};
use crate::ui::theme::{self, Palette};

const SEARCH_DELAY: Duration = Duration::from_millis(300);

pub struct McpTab {
    workspace: Option<PathBuf>,
    query: Entity<InputState>,
    results: Vec<McpListing>,
    cursor: Option<String>,
    loading: bool,
    searched: bool,
    error: Option<String>,
    installed: Vec<McpInstalled>,
    pending_reload: bool,
    _fetch: Option<Task<()>>,
    _scan: Option<Task<()>>,
    _install: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl McpTab {
    pub fn new(workspace: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search MCP registry…"));
        let subscriptions = vec![cx.subscribe(&query, |tab, _, event: &InputEvent, cx| match event {
            InputEvent::Change => tab.fetch(Some(SEARCH_DELAY), None, cx),
            InputEvent::PressEnter { .. } => tab.fetch(None, None, cx),
            _ => {}
        })];
        let mut tab = Self {
            workspace,
            query,
            results: Vec::new(),
            cursor: None,
            loading: false,
            searched: false,
            error: None,
            installed: Vec::new(),
            pending_reload: false,
            _fetch: None,
            _scan: None,
            _install: None,
            _subscriptions: subscriptions,
        };
        tab.refresh_installed(cx);
        tab
    }

    pub fn set_workspace(&mut self, workspace: Option<PathBuf>, cx: &mut Context<Self>) {
        self.workspace = workspace;
        self.refresh_installed(cx);
    }

    pub fn activate(&mut self, cx: &mut Context<Self>) {
        if !self.searched {
            self.fetch(None, None, cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_installed(cx);
        self.fetch(None, None, cx);
    }
}

fn render_section(title: &'static str, palette: Palette) -> gpui_kit::Div {
    h_flex()
        .gap_1p5()
        .px_2()
        .pt_2()
        .pb_1()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.secondary)
        .child(title)
}

fn render_note(text: impl Into<SharedString>, color: gpui_kit::Hsla) -> impl IntoElement {
    div().px_2().py_1().text_xs().text_color(color).child(text.into())
}

impl Render for McpTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let installed: Vec<AnyElement> =
            self.installed.iter().map(|item| self.render_installed(item, palette, cx)).collect();
        let results: Vec<AnyElement> =
            self.results.iter().map(|listing| self.render_listing(listing, palette, cx)).collect();
        let is_search_empty = results.is_empty() && self.searched && !self.loading && self.error.is_none();
        v_flex()
            .size_full()
            .child(
                div().px_3().pb_2().child(
                    Input::new(&self.query)
                        .small()
                        .cleanable(true)
                        .prefix(Icon::new(IconName::Search).xsmall().text_color(palette.tertiary)),
                ),
            )
            .child(
                v_flex()
                    .id("mcp-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .px_1p5()
                    .pb_3()
                    .gap_0p5()
                    .when(self.pending_reload, |list| {
                        list.child(
                            div()
                                .mx_1()
                                .mb_1()
                                .px_2p5()
                                .py_2()
                                .rounded(px(10.))
                                .bg(palette.accent_soft)
                                .text_xs()
                                .child("Restart the agent (reopen the workspace) to load MCP changes."),
                        )
                    })
                    .when(self.workspace.is_none(), |list| {
                        list.child(render_note("Open a folder to install MCP servers.", palette.tertiary))
                    })
                    .when_some(self.error.clone(), |list, error| list.child(render_note(error, palette.red)))
                    .when(!installed.is_empty(), |list| list.child(render_section("Installed", palette)).children(installed))
                    .child(render_section("Registry", palette).when(self.loading, |title| {
                        title.child(Spinner::new().xsmall().color(palette.secondary))
                    }))
                    .children(results)
                    .when(is_search_empty, |list| list.child(render_note("No servers found.", palette.tertiary)))
                    .when(self.cursor.is_some(), |list| {
                        list.child(
                            div().px_1().pt_1().child(
                                Button::new("mcp-load-more")
                                    .ghost()
                                    .small()
                                    .w_full()
                                    .label("Load more")
                                    .disabled(self.loading)
                                    .on_click(cx.listener(|tab, _, _, cx| tab.load_more(cx))),
                            ),
                        )
                    }),
            )
    }
}
