mod commands;
mod document_sync;
mod providers;
mod symbols;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use gpui_kit::{Context, Entity, Subscription, Task};
use tokio::sync::Mutex;

use crate::application::env_path;
use crate::application::lsp::manager::LspRegistry;
use crate::domain::ide_lsp::LspEvent;
use crate::runtime;
use crate::state::ide::{Diagnostic, IdeEvent, IdeState, LspStatus};

const CHANGE_DEBOUNCE: Duration = Duration::from_millis(300);

type Registry = Arc<Mutex<Option<LspRegistry>>>;

pub struct LspBridge {
    ide: Entity<IdeState>,
    registry: Registry,
    root: Option<PathBuf>,
    opened: HashSet<String>,
    pending_changes: HashMap<String, Task<()>>,
    _events: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl LspBridge {
    pub fn new(ide: Entity<IdeState>, cx: &mut Context<Self>) -> Self {
        let quit = cx.on_app_quit(|this: &mut Self, _| {
            let registry = this.registry.clone();
            async move {
                let shutdown = runtime::spawn(async move {
                    if let Some(registry) = registry.lock().await.as_mut() {
                        registry.shutdown_all().await;
                    }
                });
                let _ = shutdown.await;
            }
        });
        let subscriptions = vec![quit, cx.subscribe(&ide, |this, _, event: &IdeEvent, cx| {
            match event {
                IdeEvent::RootChanged => this.restart(cx),
                IdeEvent::DocumentOpened { path } => this.open(path.clone(), cx),
                IdeEvent::DocumentChanged { path } => this.schedule_change(path.clone(), cx),
                IdeEvent::DocumentSaved { path } => this.notify_doc(path.clone(), "textDocument/didSave"),
                IdeEvent::DocumentClosed { path } => {
                    this.opened.remove(path);
                    this.pending_changes.remove(path);
                    this.notify_doc(path.clone(), "textDocument/didClose");
                }
                IdeEvent::Reveal { .. } => {}
            }
        })];
        let mut this = Self {
            ide,
            registry: Arc::new(Mutex::new(None)),
            root: None,
            opened: HashSet::new(),
            pending_changes: HashMap::new(),
            _events: None,
            _subscriptions: subscriptions,
        };
        this.restart(cx);
        this
    }

    fn restart(&mut self, cx: &mut Context<Self>) {
        let root = self.ide.read(cx).root_path();
        if root == self.root {
            return;
        }
        self.root = root.clone();
        self.opened.clear();
        self.pending_changes.clear();
        let registry = self.registry.clone();
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<LspEvent>();
        self._events = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = rx.next().await {
                if this.update(cx, |bridge, cx| bridge.on_event(event, cx)).is_err() {
                    break;
                }
            }
        }));
        runtime::spawn(async move {
            let mut slot = registry.lock().await;
            if let Some(previous) = slot.as_mut() {
                previous.shutdown_all().await;
            }
            *slot = None;
            let Some(root) = root else { return };
            let path_var = tokio::task::spawn_blocking(|| env_path::detect_login_path().map(str::to_string))
                .await
                .ok()
                .flatten();
            let on_event: Arc<dyn Fn(LspEvent) + Send + Sync> = Arc::new(move |event| {
                let _ = tx.unbounded_send(event);
            });
            *slot = Some(LspRegistry::new(root, path_var, on_event));
        });
    }

    pub fn restart_server(&mut self, id: &str, cx: &mut Context<Self>) {
        let registry = self.registry.clone();
        let id = id.to_string();
        let reopen: Vec<String> = self.opened.drain().collect();
        cx.spawn(async move |this, cx| {
            let _ = runtime::spawn(async move {
                if let Some(registry) = registry.lock().await.as_mut() {
                    registry.stop_server(&id).await;
                }
            })
            .await;
            let _ = this.update(cx, |bridge, cx| {
                for path in reopen {
                    bridge.send_open(path, cx);
                }
            });
        })
        .detach();
    }

    fn on_event(&mut self, event: LspEvent, cx: &mut Context<Self>) {
        match event {
            LspEvent::Status { server, state, message } => {
                self.ide.update(cx, |ide, cx| ide.set_lsp_status(server, LspStatus { state, message }, cx));
            }
            LspEvent::Diagnostics { path, diagnostics } => {
                let parsed: Vec<lsp_types::Diagnostic> = serde_json::from_value(diagnostics).unwrap_or_default();
                let summary = parsed.iter().map(summarize).collect();
                let editor = self.ide.read(cx).find_document(&path).map(|document| document.editor.clone());
                if let Some(editor) = editor {
                    editor.update(cx, |editor, cx| {
                        let text = editor.text().clone();
                        if let Some(set) = editor.diagnostics_mut() {
                            set.reset(&text);
                            set.extend(parsed);
                        }
                        cx.notify();
                    });
                }
                self.ide.update(cx, |ide, cx| ide.set_diagnostics(path, summary, cx));
            }
        }
    }
}

fn summarize(diagnostic: &lsp_types::Diagnostic) -> Diagnostic {
    let severity = match diagnostic.severity {
        Some(lsp_types::DiagnosticSeverity::WARNING) => 2,
        Some(lsp_types::DiagnosticSeverity::INFORMATION) => 3,
        Some(lsp_types::DiagnosticSeverity::HINT) => 4,
        _ => 1,
    };
    Diagnostic {
        severity,
        message: diagnostic.message.clone(),
        source: diagnostic.source.clone(),
        line: diagnostic.range.start.line + 1,
        column: diagnostic.range.start.character + 1,
    }
}
