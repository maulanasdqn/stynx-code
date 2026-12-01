use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::install_dialog::{self, Installed, McpInstallForm};
use crate::application::mcp::{config, registry};
use crate::domain::ide_mcp::{McpInstalled, McpListing};
use crate::runtime;
use crate::ui::theme::{self, Palette};

const SEARCH_DELAY: Duration = Duration::from_millis(300);

fn kind_label(kind: &str) -> &str {
    match kind {
        "npm" => "npm",
        "pypi" => "PyPI",
        "oci" => "Docker",
        "remote" => "Remote",
        other => other,
    }
}

fn command_line(installed: &McpInstalled) -> String {
    std::iter::once(installed.entry.command.as_str())
        .chain(installed.entry.args.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The MCP tab: servers configured for this workspace and the user, and a
/// search of the official MCP registry with one-click installs.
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

    /// Runs the first registry search when the tab is first shown.
    pub fn activate(&mut self, cx: &mut Context<Self>) {
        if !self.searched {
            self.fetch(None, None, cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_installed(cx);
        self.fetch(None, None, cx);
    }

    /// Queries the registry for the current search text. With a `cursor` the
    /// page is appended to the results instead of replacing them.
    fn fetch(&mut self, delay: Option<Duration>, cursor: Option<String>, cx: &mut Context<Self>) {
        self.searched = true;
        let query = self.query.read(cx).value().to_string();
        self._fetch = Some(cx.spawn(async move |this, cx| {
            if let Some(delay) = delay {
                cx.background_executor().timer(delay).await;
            }
            let started = this.update(cx, |tab, cx| {
                tab.loading = true;
                tab.error = None;
                cx.notify();
            });
            if started.is_err() {
                return;
            }
            let append = cursor.is_some();
            let page = runtime::run(async move { registry::search(&query, cursor.as_deref()).await }).await;
            this.update(cx, |tab, cx| {
                tab.loading = false;
                match page {
                    Ok(page) => {
                        if append {
                            tab.results.extend(page.servers);
                        } else {
                            tab.results = page.servers;
                        }
                        tab.cursor = page.next_cursor;
                    }
                    Err(error) => tab.error = Some(format!("MCP registry: {error}")),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn load_more(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        if let Some(cursor) = self.cursor.clone() {
            self.fetch(None, Some(cursor), cx);
        }
    }

    fn refresh_installed(&mut self, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.clone() else {
            self.installed.clear();
            cx.notify();
            return;
        };
        self._scan = Some(cx.spawn(async move |this, cx| {
            let installed = runtime::blocking(move || Ok(config::installed(&workspace))).await;
            this.update(cx, |tab, cx| {
                match installed {
                    Ok(installed) => tab.installed = installed,
                    Err(error) => tab.error = Some(error),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn uninstall(&mut self, scope: String, name: String, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.clone() else { return };
        cx.spawn(async move |this, cx| {
            let result = runtime::blocking(move || config::uninstall(&scope, &workspace, &name)).await;
            this.update(cx, |tab, cx| {
                match result {
                    Ok(()) => tab.pending_reload = true,
                    Err(error) => tab.error = Some(error),
                }
                tab.refresh_installed(cx);
            })
            .ok();
        })
        .detach();
    }

    fn open_install(&mut self, listing: &McpListing, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(workspace), Some(plan)) = (self.workspace.clone(), listing.plan.clone()) else { return };
        let form: Entity<McpInstallForm> = install_dialog::open(listing, plan, workspace, window, cx);
        self._install = Some(cx.subscribe(&form, |tab, _, _: &Installed, cx| {
            tab.pending_reload = true;
            tab.refresh_installed(cx);
        }));
    }

    fn render_installed(&self, item: &McpInstalled, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let key = format!("{}-{}", item.scope, item.name);
        let scope = item.scope.clone();
        let name = item.name.clone();
        h_flex()
            .id(SharedString::from(format!("mcp-installed-{key}")))
            .gap_2()
            .px_2()
            .py_1p5()
            .rounded(px(10.))
            .hover(move |style| style.bg(palette.hover))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(div().min_w_0().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).child(item.name.clone()))
                            .child(badge(item.scope.clone(), palette)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_color(palette.tertiary)
                            .child(command_line(item)),
                    ),
            )
            .child(
                Button::new(SharedString::from(format!("mcp-remove-{key}")))
                    .xsmall()
                    .label("Remove")
                    .on_click(cx.listener(move |tab, _, _, cx| tab.uninstall(scope.clone(), name.clone(), cx))),
            )
            .into_any_element()
    }

    fn render_listing(&self, listing: &McpListing, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let id = listing.id.clone();
        let links = [
            listing.repository.clone().map(|url| {
                let icon = if url.contains("github.com") { IconName::Github } else { IconName::ExternalLink };
                (url, icon, "Open repository", "repo")
            }),
            listing.website.clone().map(|url| (url, IconName::Globe, "Open website", "web")),
        ];
        let link_buttons = links.into_iter().flatten().map(|(url, icon, tooltip, kind)| {
            Button::new(SharedString::from(format!("mcp-{kind}-{id}")))
                .ghost()
                .xsmall()
                .icon(icon)
                .tooltip(tooltip)
                .on_click(move |_, _, cx| cx.open_url(&url))
        });
        let install = match &listing.plan {
            Some(_) => {
                let listing = listing.clone();
                Button::new(SharedString::from(format!("mcp-install-{id}")))
                    .xsmall()
                    .primary()
                    .label("Install")
                    .disabled(self.workspace.is_none())
                    .on_click(cx.listener(move |tab, _, window, cx| tab.open_install(&listing, window, cx)))
            }
            None => Button::new(SharedString::from(format!("mcp-manual-{id}")))
                .xsmall()
                .label("Manual setup")
                .tooltip("The registry has no install recipe for this server — see its repository.")
                .disabled(true),
        };

        v_flex()
            .id(SharedString::from(format!("mcp-listing-{id}")))
            .gap_0p5()
            .px_2()
            .py_1p5()
            .rounded(px(10.))
            .hover(move |style| style.bg(palette.hover))
            .child(
                h_flex()
                    .gap_1p5()
                    .child(div().min_w_0().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).child(listing.title.clone()))
                    .when_some(listing.plan.as_ref(), |row, plan| row.child(badge(kind_label(&plan.kind).to_string(), palette))),
            )
            .when(!listing.description.is_empty(), |card| {
                card.child(div().line_clamp(2).text_xs().text_color(palette.secondary).child(listing.description.clone()))
            })
            .child(
                div()
                    .truncate()
                    .text_xs()
                    .text_color(palette.tertiary)
                    .child(if listing.version.is_empty() { id.clone() } else { format!("{id} · v{}", listing.version) }),
            )
            .child(h_flex().pt_1().gap_1().children(link_buttons).child(div().flex_1()).child(install))
            .into_any_element()
    }
}

fn badge(text: String, palette: Palette) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .px_1p5()
        .rounded_full()
        .bg(palette.accent_soft)
        .text_color(palette.accent)
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .child(text)
}

fn section(title: &'static str, palette: Palette) -> gpui_kit::Div {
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

fn note(text: impl Into<SharedString>, color: gpui_kit::Hsla) -> impl IntoElement {
    div().px_2().py_1().text_xs().text_color(color).child(text.into())
}

impl Render for McpTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let installed: Vec<AnyElement> =
            self.installed.iter().map(|item| self.render_installed(item, palette, cx)).collect();
        let results: Vec<AnyElement> =
            self.results.iter().map(|listing| self.render_listing(listing, palette, cx)).collect();
        let no_results = results.is_empty() && self.searched && !self.loading && self.error.is_none();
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
                        list.child(note("Open a folder to install MCP servers.", palette.tertiary))
                    })
                    .when_some(self.error.clone(), |list, error| list.child(note(error, palette.red)))
                    .when(!installed.is_empty(), |list| list.child(section("Installed", palette)).children(installed))
                    .child(section("Registry", palette).when(self.loading, |title| {
                        title.child(Spinner::new().xsmall().color(palette.secondary))
                    }))
                    .children(results)
                    .when(no_results, |list| list.child(note("No servers found.", palette.tertiary)))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ide_mcp::McpEntry;

    #[test]
    fn kinds_have_display_names() {
        assert_eq!(kind_label("pypi"), "PyPI");
        assert_eq!(kind_label("oci"), "Docker");
        assert_eq!(kind_label("cargo"), "cargo");
    }

    #[test]
    fn installed_entries_show_their_command() {
        let installed = McpInstalled {
            name: "fs".into(),
            scope: "user".into(),
            entry: McpEntry { command: "npx".into(), args: vec!["-y".into(), "@x/fs".into()], ..Default::default() },
        };
        assert_eq!(command_line(&installed), "npx -y @x/fs");
    }
}
