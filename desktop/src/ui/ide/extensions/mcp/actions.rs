use std::time::Duration;

use gpui_kit::{Context, Entity, Window};

use super::McpTab;
use super::super::install_dialog::{self, Installed, McpInstallForm};
use crate::application::mcp::{config, registry};
use crate::domain::ide_mcp::McpListing;
use crate::runtime;

impl McpTab {
    pub(super) fn fetch(&mut self, delay: Option<Duration>, cursor: Option<String>, cx: &mut Context<Self>) {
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

    pub(super) fn load_more(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        if let Some(cursor) = self.cursor.clone() {
            self.fetch(None, Some(cursor), cx);
        }
    }

    pub(super) fn refresh_installed(&mut self, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.clone() else {
            self.installed.clear();
            cx.notify();
            return;
        };
        self._scan = Some(cx.spawn(async move |this, cx| {
            let installed = runtime::run_blocking(move || Ok(config::load_installed(&workspace))).await;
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

    pub(super) fn uninstall(&mut self, scope: String, name: String, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.clone() else { return };
        cx.spawn(async move |this, cx| {
            let result = runtime::run_blocking(move || config::uninstall(&scope, &workspace, &name)).await;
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

    pub(super) fn open_install(&mut self, listing: &McpListing, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(workspace), Some(plan)) = (self.workspace.clone(), listing.plan.clone()) else { return };
        let form: Entity<McpInstallForm> = install_dialog::open(listing, plan, workspace, window, cx);
        self._install = Some(cx.subscribe(&form, |tab, _, _: &Installed, cx| {
            tab.pending_reload = true;
            tab.refresh_installed(cx);
        }));
    }
}
