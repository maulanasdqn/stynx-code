use std::collections::{HashMap, HashSet};

use futures::StreamExt as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, EventEmitter, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, Window,
    div, prelude::FluentBuilder as _, px,
};

use crate::application::env_path::login_path;
use crate::application::lsp::catalog::{SERVERS, install_dir, resolve, spec_by_id};
use crate::application::lsp::install::npm;
use crate::domain::ide_lsp::ServerInfo;
use crate::runtime;
use crate::ui::TooltipText as _;
use crate::ui::theme::{self, Palette};

const LOG_LINES: usize = 6;

pub enum ServersEvent {
    /// An install or uninstall of the server `id` finished successfully.
    Changed { id: String },
}

#[derive(Debug, PartialEq, Eq)]
enum Status<'a> {
    Managed,
    Found(&'a str),
    Installable,
    Manual(&'a str),
}

fn status(server: &ServerInfo) -> Status<'_> {
    match &server.location {
        Some(_) if server.managed => Status::Managed,
        Some(path) => Status::Found(path),
        None if server.installable => Status::Installable,
        None => Status::Manual(&server.hint),
    }
}

fn matches_filter(server: &ServerInfo, needle: &str) -> bool {
    needle.is_empty()
        || server.name.to_lowercase().contains(needle)
        || server.extensions.iter().any(|ext| ext.contains(needle))
}

fn scan() -> Vec<ServerInfo> {
    let path_var = login_path();
    let managed_root = install_dir();
    SERVERS
        .iter()
        .map(|spec| {
            let location = resolve(spec, path_var).map(|(path, _)| path);
            let managed = matches!((&location, &managed_root), (Some(path), Some(root)) if path.starts_with(root));
            ServerInfo {
                id: spec.id.into(),
                name: spec.name.into(),
                extensions: spec.extensions.iter().map(|ext| ext.to_string()).collect(),
                location: location.map(|path| path.to_string_lossy().to_string()),
                managed,
                installable: !spec.npm.is_empty(),
                hint: spec.hint.into(),
            }
        })
        .collect()
}

/// The LSP tab: every catalog server with where it was found, and npm
/// install/uninstall for the ones Stynx can manage under `~/.stynx/lsp`.
pub struct ServersTab {
    filter: Entity<InputState>,
    servers: Vec<ServerInfo>,
    busy: HashSet<String>,
    logs: HashMap<String, Vec<String>>,
    errors: HashMap<String, String>,
    error: Option<String>,
    _scan: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ServersEvent> for ServersTab {}

impl ServersTab {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Search language servers…"));
        let subscriptions = vec![cx.subscribe(&filter, |_, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        })];
        let mut tab = Self {
            filter,
            servers: Vec::new(),
            busy: HashSet::new(),
            logs: HashMap::new(),
            errors: HashMap::new(),
            error: None,
            _scan: None,
            _subscriptions: subscriptions,
        };
        tab.refresh(cx);
        tab
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self._scan = Some(cx.spawn(async move |this, cx| {
            let scanned = runtime::blocking(|| Ok(scan())).await;
            this.update(cx, |tab, cx| {
                match scanned {
                    Ok(servers) => {
                        tab.servers = servers;
                        tab.error = None;
                    }
                    Err(error) => tab.error = Some(error),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn run(&mut self, id: String, uninstall: bool, cx: &mut Context<Self>) {
        let Some(spec) = spec_by_id(&id) else { return };
        if !self.busy.insert(id.clone()) {
            return;
        }
        self.errors.remove(&id);
        self.logs.insert(id.clone(), Vec::new());
        cx.notify();

        let (sender, mut lines) = futures::channel::mpsc::unbounded::<String>();
        let log_id = id.clone();
        cx.spawn(async move |this, cx| {
            while let Some(line) = lines.next().await {
                if this.update(cx, |tab, cx| tab.push_log(&log_id, line, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            let result = match runtime::blocking(|| Ok(login_path())).await {
                Ok(path_var) => {
                    runtime::run(async move {
                        let sink = move |line: String| {
                            sender.unbounded_send(line).ok();
                        };
                        npm(spec, uninstall, path_var, sink).await
                    })
                    .await
                }
                Err(error) => Err(error),
            };
            this.update(cx, |tab, cx| tab.finish(id, result, cx)).ok();
        })
        .detach();
    }

    fn push_log(&mut self, id: &str, line: String, cx: &mut Context<Self>) {
        let log = self.logs.entry(id.to_string()).or_default();
        log.push(line);
        if log.len() > LOG_LINES {
            log.drain(..log.len() - LOG_LINES);
        }
        cx.notify();
    }

    fn finish(&mut self, id: String, result: Result<(), String>, cx: &mut Context<Self>) {
        self.busy.remove(&id);
        match result {
            Ok(()) => cx.emit(ServersEvent::Changed { id }),
            Err(error) => {
                self.errors.insert(id, error);
            }
        }
        self.refresh(cx);
        cx.notify();
    }

    fn render_server(&self, server: &ServerInfo, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let id = server.id.clone();
        let busy = self.busy.contains(&id);
        let mono = cx.theme().mono_font_family.clone();
        let log = self
            .logs
            .get(&id)
            .filter(|lines| busy || (!lines.is_empty() && server.location.is_none()))
            .map(|lines| if lines.is_empty() { "Starting npm…".to_string() } else { lines.join("\n") });

        let action = if busy {
            Some(Spinner::new().xsmall().color(palette.secondary).into_any_element())
        } else if server.managed {
            let id = id.clone();
            Some(
                Button::new(SharedString::from(format!("lsp-remove-{id}")))
                    .xsmall()
                    .label("Remove")
                    .on_click(cx.listener(move |tab, _, _, cx| tab.run(id.clone(), true, cx)))
                    .into_any_element(),
            )
        } else if server.location.is_none() && server.installable {
            let id = id.clone();
            Some(
                Button::new(SharedString::from(format!("lsp-install-{id}")))
                    .xsmall()
                    .primary()
                    .label("Install")
                    .on_click(cx.listener(move |tab, _, _, cx| tab.run(id.clone(), false, cx)))
                    .into_any_element(),
            )
        } else {
            None
        };

        let detail = match status(server) {
            Status::Managed => div().child("Installed by Stynx").into_any_element(),
            Status::Found(path) => div()
                .id(SharedString::from(format!("lsp-path-{id}")))
                .truncate()
                .tooltip_text(path.to_string())
                .child(path.to_string())
                .into_any_element(),
            Status::Installable => div().child("Not installed — installs into ~/.stynx/lsp with npm").into_any_element(),
            Status::Manual(hint) => v_flex()
                .child("Not found. Install with:")
                .child(div().font_family(mono.clone()).text_color(palette.label).child(hint.to_string()))
                .into_any_element(),
        };

        v_flex()
            .id(SharedString::from(format!("lsp-{id}")))
            .gap_0p5()
            .px_2()
            .py_1p5()
            .rounded(px(10.))
            .hover(move |style| style.bg(palette.hover))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .size(px(7.))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(if server.location.is_some() { palette.green } else { palette.tertiary }),
                    )
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(server.name.clone()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .font_family(mono.clone())
                            .text_color(palette.tertiary)
                            .child(format!(".{}", server.extensions.join(" ."))),
                    )
                    .children(action),
            )
            .child(div().pl(px(15.)).min_w_0().text_xs().text_color(palette.secondary).child(detail))
            .when_some(self.errors.get(&id), |card, error| {
                card.child(div().pl(px(15.)).text_xs().text_color(palette.red).child(error.clone()))
            })
            .when_some(log, |card, log| {
                card.child(
                    div()
                        .ml(px(15.))
                        .mt_1()
                        .px_2()
                        .py_1p5()
                        .rounded(px(6.))
                        .bg(palette.hover)
                        .font_family(mono)
                        .text_size(px(10.))
                        .text_color(palette.secondary)
                        .child(log),
                )
            })
            .into_any_element()
    }
}

impl Render for ServersTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let needle = self.filter.read(cx).value().trim().to_lowercase();
        let rows: Vec<AnyElement> = self
            .servers
            .iter()
            .filter(|server| matches_filter(server, &needle))
            .map(|server| self.render_server(server, palette, cx))
            .collect();
        let empty = rows.is_empty() && !self.servers.is_empty();
        v_flex()
            .size_full()
            .child(
                div().px_3().pb_2().child(
                    Input::new(&self.filter)
                        .small()
                        .cleanable(true)
                        .prefix(Icon::new(IconName::Search).xsmall().text_color(palette.tertiary)),
                ),
            )
            .child(
                v_flex()
                    .id("lsp-servers")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .px_1p5()
                    .pb_3()
                    .gap_0p5()
                    .when_some(self.error.clone(), |list, error| {
                        list.child(div().px_2().py_1().text_xs().text_color(palette.red).child(error))
                    })
                    .children(rows)
                    .when(empty, |list| {
                        list.child(div().px_2().py_2().text_sm().text_color(palette.tertiary).child("No matching language servers."))
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(location: Option<&str>, managed: bool, installable: bool) -> ServerInfo {
        ServerInfo {
            id: "typescript".into(),
            name: "TypeScript".into(),
            extensions: vec!["ts".into(), "tsx".into()],
            location: location.map(str::to_string),
            managed,
            installable,
            hint: "rustup component add rust-analyzer".into(),
        }
    }

    #[test]
    fn status_reflects_location_and_ownership() {
        assert_eq!(status(&server(Some("/home/u/.stynx/lsp/node_modules/.bin/vtsls"), true, true)), Status::Managed);
        assert_eq!(status(&server(Some("/usr/local/bin/vtsls"), false, true)), Status::Found("/usr/local/bin/vtsls"));
        assert_eq!(status(&server(None, false, true)), Status::Installable);
        assert_eq!(status(&server(None, false, false)), Status::Manual("rustup component add rust-analyzer"));
    }

    #[test]
    fn filter_matches_name_or_extension() {
        let ts = server(None, false, true);
        assert!(matches_filter(&ts, ""));
        assert!(matches_filter(&ts, "type"));
        assert!(matches_filter(&ts, "tsx"));
        assert!(!matches_filter(&ts, "rust"));
    }
}
