mod status;
mod view;

use std::collections::{HashMap, HashSet};

use futures::StreamExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext as _, Context, Entity, EventEmitter, Subscription, Task, Window};

use crate::application::env_path::detect_login_path;
use crate::application::lsp::catalog::find_spec_by_id;
use crate::application::lsp::install::run_npm;
use crate::domain::ide_lsp::ServerListing;
use crate::runtime;
use status::detect_servers;

const LOG_LINES: usize = 6;

pub enum ServersEvent {
    Changed { id: String },
}

pub struct ServersTab {
    filter: Entity<InputState>,
    servers: Vec<ServerListing>,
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
            let scanned = runtime::run_blocking(|| Ok(detect_servers())).await;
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
        let Some(spec) = find_spec_by_id(&id) else { return };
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
            let result = match runtime::run_blocking(|| Ok(detect_login_path())).await {
                Ok(path_var) => {
                    runtime::run(async move {
                        let sink = move |line: String| {
                            sender.unbounded_send(line).ok();
                        };
                        run_npm(spec, uninstall, path_var, sink).await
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
}
