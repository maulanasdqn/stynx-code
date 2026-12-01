use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, anyhow};
use futures::StreamExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{
    CompletionProvider, DefinitionProvider, EditorState, HoverProvider, Rope, RopeExt as _,
};
use gpui_kit::component::{Sizable as _, WindowExt as _, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, WeakEntity, Window, px,
};
use lsp_types::{
    CompletionContext, CompletionResponse, DocumentSymbolResponse, GotoDefinitionResponse, Hover,
    LocationLink, SymbolKind, TextEdit,
};
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::application::env_path;
use crate::application::lsp::manager::LspManager;
use crate::application::lsp::uri::from_uri;
use crate::domain::ide_lsp::LspEvent;
use crate::runtime;
use crate::state::ide::{Diagnostic, IdeEvent, IdeState, LspStatus};

const CHANGE_DEBOUNCE: Duration = Duration::from_millis(300);

type Manager = Arc<Mutex<Option<LspManager>>>;

/// Connects open documents to their language servers: keeps the servers'
/// copies in sync, installs completion / hover / definition providers on the
/// editors, and routes diagnostics and status back into [`IdeState`].
pub struct LspBridge {
    ide: Entity<IdeState>,
    manager: Manager,
    root: Option<PathBuf>,
    opened: HashSet<String>,
    pending_changes: HashMap<String, Task<()>>,
    _events: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl LspBridge {
    pub fn new(ide: Entity<IdeState>, cx: &mut Context<Self>) -> Self {
        let quit = cx.on_app_quit(|this: &mut Self, _| {
            let manager = this.manager.clone();
            async move {
                let shutdown = runtime::spawn(async move {
                    if let Some(manager) = manager.lock().await.as_mut() {
                        manager.shutdown_all().await;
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
            manager: Arc::new(Mutex::new(None)),
            root: None,
            opened: HashSet::new(),
            pending_changes: HashMap::new(),
            _events: None,
            _subscriptions: subscriptions,
        };
        this.restart(cx);
        this
    }

    /// Starts a fresh manager for the current workspace root, shutting down
    /// the servers of the previous one.
    fn restart(&mut self, cx: &mut Context<Self>) {
        let root = self.ide.read(cx).root_path();
        if root == self.root {
            return;
        }
        self.root = root.clone();
        self.opened.clear();
        self.pending_changes.clear();
        let manager = self.manager.clone();
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<LspEvent>();
        self._events = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = rx.next().await {
                if this.update(cx, |bridge, cx| bridge.handle_event(event, cx)).is_err() {
                    break;
                }
            }
        }));
        runtime::spawn(async move {
            let mut slot = manager.lock().await;
            if let Some(previous) = slot.as_mut() {
                previous.shutdown_all().await;
            }
            *slot = None;
            let Some(root) = root else { return };
            let path_var = tokio::task::spawn_blocking(|| env_path::login_path().map(str::to_string))
                .await
                .ok()
                .flatten();
            let on_event: Arc<dyn Fn(LspEvent) + Send + Sync> = Arc::new(move |event| {
                let _ = tx.unbounded_send(event);
            });
            *slot = Some(LspManager::new(root, path_var, on_event));
        });
    }

    /// Restarts one server after it was installed or removed.
    pub fn restart_server(&mut self, id: &str, cx: &mut Context<Self>) {
        let manager = self.manager.clone();
        let id = id.to_string();
        let reopen: Vec<String> = self.opened.drain().collect();
        cx.spawn(async move |this, cx| {
            let _ = runtime::spawn(async move {
                if let Some(manager) = manager.lock().await.as_mut() {
                    manager.forget(&id).await;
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

    fn handle_event(&mut self, event: LspEvent, cx: &mut Context<Self>) {
        match event {
            LspEvent::Status { server, state, message } => {
                self.ide.update(cx, |ide, cx| ide.set_lsp_status(server, LspStatus { state, message }, cx));
            }
            LspEvent::Diagnostics { path, diagnostics } => {
                let parsed: Vec<lsp_types::Diagnostic> = serde_json::from_value(diagnostics).unwrap_or_default();
                let summary = parsed.iter().map(summarize).collect();
                let editor = self.ide.read(cx).document(&path).map(|document| document.editor.clone());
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

    fn open(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(document) = self.ide.read(cx).document(&path) else { return };
        let editor = document.editor.clone();
        let provider = Rc::new(DocumentProvider {
            manager: self.manager.clone(),
            path: path.clone(),
            ide: self.ide.downgrade(),
            root: self.root.clone(),
        });
        editor.update(cx, |editor, _| {
            let lsp = editor.lsp_mut();
            lsp.completion_provider = Some(provider.clone());
            lsp.hover_provider = Some(provider.clone());
            lsp.definition_provider = Some(provider.clone());
            let show = provider.clone();
            lsp.show_document = Some(Rc::new(move |params, window, cx| show.show_document(params, window, cx)));
        });
        self.send_open(path, cx);
    }

    fn send_open(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(document) = self.ide.read(cx).document(&path) else { return };
        let text = document.editor.read(cx).value().to_string();
        self.opened.insert(path.clone());
        let manager = self.manager.clone();
        runtime::spawn(async move {
            // The manager is created asynchronously; give it a moment on startup.
            for _ in 0..20 {
                if manager.lock().await.is_some() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            if let Some(manager) = manager.lock().await.as_mut() {
                let _ = manager.open(&path, &text).await;
            }
        });
    }

    fn schedule_change(&mut self, path: String, cx: &mut Context<Self>) {
        if !self.opened.contains(&path) {
            return;
        }
        let task = cx.spawn({
            let path = path.clone();
            async move |this, cx| {
                cx.background_executor().timer(CHANGE_DEBOUNCE).await;
                let _ = this.update(cx, |bridge, cx| bridge.send_change(&path, cx));
            }
        });
        self.pending_changes.insert(path, task);
    }

    fn send_change(&mut self, path: &str, cx: &mut Context<Self>) {
        self.pending_changes.remove(path);
        let Some(document) = self.ide.read(cx).document(path) else { return };
        let text = document.editor.read(cx).value().to_string();
        let version = document.version;
        let manager = self.manager.clone();
        let path = path.to_string();
        runtime::spawn(async move {
            if let Some(manager) = manager.lock().await.as_mut() {
                let _ = manager.change(&path, &text, version).await;
            }
        });
    }

    fn notify_doc(&self, path: String, method: &'static str) {
        let manager = self.manager.clone();
        runtime::spawn(async move {
            if let Some(manager) = manager.lock().await.as_mut() {
                let _ = manager.notify_doc(&path, method).await;
            }
        });
    }

    fn active_document(&self, cx: &App) -> Option<(String, Entity<EditorState>)> {
        let tab = self.ide.read(cx).active_tab()?;
        Some((tab.path.clone(), tab.document()?.editor.clone()))
    }

    /// ⇧⌥F: formats the active document with its language server.
    pub fn format_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, editor)) = self.active_document(cx) else { return };
        self.send_change(&path, cx);
        let manager = self.manager.clone();
        let params = json!({ "options": { "tabSize": 4, "insertSpaces": true } });
        let request = runtime::spawn(request_doc(manager, path, "textDocument/formatting", params));
        let ide = self.ide.clone();
        cx.spawn_in(window, async move |_, cx| {
            let result = request.await.map_err(|error| error.to_string()).and_then(|result| result);
            let _ = cx.update(|window, cx| match result {
                Ok(Value::Null) => ide.update(cx, |ide, cx| ide.set_message("No formatter for this file", cx)),
                Ok(value) => {
                    let mut edits: Vec<TextEdit> = serde_json::from_value(value).unwrap_or_default();
                    edits.sort_by(|a, b| {
                        (b.range.start.line, b.range.start.character).cmp(&(a.range.start.line, a.range.start.character))
                    });
                    editor.update(cx, |editor, cx| editor.apply_lsp_edits(&edits, window, cx));
                }
                Err(error) => ide.update(cx, |ide, cx| ide.set_message(error, cx)),
            });
        })
        .detach();
    }

    /// ⌘⇧O: lists the active document's symbols and jumps to the chosen one.
    pub fn go_to_symbol(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, _)) = self.active_document(cx) else { return };
        self.send_change(&path, cx);
        let manager = self.manager.clone();
        let request = runtime::spawn(request_doc(manager, path.clone(), "textDocument/documentSymbol", json!({})));
        let ide = self.ide.clone();
        cx.spawn_in(window, async move |_, cx| {
            let result = request.await.map_err(|error| error.to_string()).and_then(|result| result);
            let symbols = match result {
                Ok(value) => flatten_symbols(serde_json::from_value::<Option<DocumentSymbolResponse>>(value).ok().flatten()),
                Err(error) => {
                    let _ = cx.update(|_, cx| ide.update(cx, |ide, cx| ide.set_message(error, cx)));
                    return;
                }
            };
            let _ = cx.update(|window, cx| show_symbols(ide, path, symbols, window, cx));
        })
        .detach();
    }
}

async fn request_doc(manager: Manager, path: String, method: &'static str, params: Value) -> Result<Value, String> {
    let target = match manager.lock().await.as_mut() {
        Some(manager) => manager.target(&path).await,
        None => None,
    };
    match target {
        Some(target) => target.request_doc(method, params).await,
        None => Ok(Value::Null),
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

#[derive(Clone)]
struct SymbolEntry {
    name: String,
    detail: String,
    depth: usize,
    line: u32,
    column: u32,
}

fn flatten_symbols(response: Option<DocumentSymbolResponse>) -> Vec<SymbolEntry> {
    fn walk(symbols: &[lsp_types::DocumentSymbol], depth: usize, out: &mut Vec<SymbolEntry>) {
        for symbol in symbols {
            out.push(SymbolEntry {
                name: symbol.name.clone(),
                detail: kind_label(symbol.kind).to_string(),
                depth,
                line: symbol.selection_range.start.line + 1,
                column: symbol.selection_range.start.character + 1,
            });
            if let Some(children) = &symbol.children {
                walk(children, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    match response {
        Some(DocumentSymbolResponse::Nested(symbols)) => walk(&symbols, 0, &mut out),
        Some(DocumentSymbolResponse::Flat(symbols)) => out.extend(symbols.into_iter().map(|symbol| SymbolEntry {
            detail: kind_label(symbol.kind).to_string(),
            name: symbol.name,
            depth: 0,
            line: symbol.location.range.start.line + 1,
            column: symbol.location.range.start.character + 1,
        })),
        None => {}
    }
    out
}

fn kind_label(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::FUNCTION | SymbolKind::METHOD => "function",
        SymbolKind::CLASS | SymbolKind::STRUCT => "type",
        SymbolKind::ENUM => "enum",
        SymbolKind::INTERFACE => "interface",
        SymbolKind::MODULE | SymbolKind::NAMESPACE => "module",
        SymbolKind::CONSTANT => "constant",
        SymbolKind::VARIABLE => "variable",
        SymbolKind::FIELD | SymbolKind::PROPERTY => "field",
        _ => "symbol",
    }
}

fn show_symbols(ide: Entity<IdeState>, path: String, symbols: Vec<SymbolEntry>, window: &mut Window, cx: &mut App) {
    if symbols.is_empty() {
        ide.update(cx, |ide, cx| ide.set_message("No symbols (is a language server running?)", cx));
        return;
    }
    window.open_dialog(cx, move |dialog, _, cx| {
        let palette = *crate::ui::theme::palette(cx);
        let rows = symbols.iter().enumerate().map(|(index, symbol)| {
            let ide = ide.clone();
            let path = path.clone();
            let (line, column) = (symbol.line, symbol.column);
            Button::new(SharedString::from(format!("symbol-{index}")))
                .ghost()
                .small()
                .w_full()
                .pl(px(8. + symbol.depth as f32 * 14.))
                .label(format!("{}  ·  {}  ·  L{}", symbol.name, symbol.detail, symbol.line))
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    let path = path.clone();
                    ide.update(cx, |ide, cx| ide.open_file_at(path, Some((line, column)), window, cx));
                })
        });
        dialog
            .w(px(520.))
            .title("Go to Symbol")
            .child(
                v_flex()
                    .id("symbols")
                    .max_h(px(420.))
                    .overflow_y_scroll()
                    .text_color(palette.label)
                    .children(rows),
            )
    });
}

/// Per-document provider handed to the editor.
struct DocumentProvider {
    manager: Manager,
    path: String,
    ide: WeakEntity<IdeState>,
    root: Option<PathBuf>,
}

impl DocumentProvider {
    /// Sends the editor's current text, then makes a positional request.
    fn request_at(&self, text: &Rope, offset: usize, method: &'static str, cx: &mut App) -> Task<Result<Value>> {
        let position = text.offset_to_position(offset);
        let text = text.to_string();
        let version = self
            .ide
            .upgrade()
            .and_then(|ide| ide.read(cx).document(&self.path).map(|document| document.version))
            .unwrap_or(1);
        let manager = self.manager.clone();
        let path = self.path.clone();
        let request = runtime::spawn(async move {
            let target = match manager.lock().await.as_mut() {
                Some(manager) => {
                    manager.change(&path, &text, version).await?;
                    manager.target(&path).await
                }
                None => None,
            };
            match target {
                Some(target) => target.request_at(method, position.line, position.character).await,
                None => Ok(Value::Null),
            }
        });
        cx.background_spawn(async move {
            request.await.map_err(|error| anyhow!(error.to_string()))?.map_err(|error| anyhow!(error))
        })
    }

    fn show_document(&self, params: &lsp_types::ShowDocumentParams, window: &mut Window, cx: &mut App) -> bool {
        let Some(absolute) = from_uri(params.uri.as_str()) else { return false };
        let Some(root) = &self.root else { return false };
        let Ok(relative) = absolute.strip_prefix(root) else { return false };
        let relative = relative.to_string_lossy().replace('\\', "/");
        if relative == self.path {
            return false;
        }
        let (line, column) = params
            .selection
            .map(|range| (range.start.line + 1, range.start.character + 1))
            .unwrap_or((1, 1));
        let Some(ide) = self.ide.upgrade() else { return false };
        ide.update(cx, |ide, cx| ide.open_file_at(relative, Some((line, column)), window, cx));
        true
    }
}

impl CompletionProvider for DocumentProvider {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let request = self.request_at(text, offset, "textDocument/completion", cx);
        cx.background_spawn(async move {
            let value = request.await?;
            Ok(serde_json::from_value::<Option<CompletionResponse>>(value)
                .ok()
                .flatten()
                .unwrap_or(CompletionResponse::Array(Vec::new())))
        })
    }

    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _cx: &mut App) -> bool {
        new_text
            .chars()
            .last()
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '.' | ':' | '_' | '>' | '/' | '@' | '<' | '"' | '\''))
    }
}

impl HoverProvider for DocumentProvider {
    fn hover(&self, text: &Rope, offset: usize, _window: &mut Window, cx: &mut App) -> Task<Result<Option<Hover>>> {
        let request = self.request_at(text, offset, "textDocument/hover", cx);
        cx.background_spawn(async move {
            let value = request.await?;
            Ok(serde_json::from_value::<Option<Hover>>(value).ok().flatten())
        })
    }
}

impl DefinitionProvider for DocumentProvider {
    fn definitions(
        &self,
        text: &Rope,
        offset: usize,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Vec<LocationLink>>> {
        let request = self.request_at(text, offset, "textDocument/definition", cx);
        cx.background_spawn(async move {
            let value = request.await?;
            let links = match serde_json::from_value::<Option<GotoDefinitionResponse>>(value).ok().flatten() {
                Some(GotoDefinitionResponse::Scalar(location)) => vec![to_link(location)],
                Some(GotoDefinitionResponse::Array(locations)) => locations.into_iter().map(to_link).collect(),
                Some(GotoDefinitionResponse::Link(links)) => links,
                None => Vec::new(),
            };
            Ok(links)
        })
    }
}

fn to_link(location: lsp_types::Location) -> LocationLink {
    LocationLink {
        origin_selection_range: None,
        target_uri: location.uri,
        target_range: location.range,
        target_selection_range: location.range,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_symbols_flatten_with_depth() {
        let json = serde_json::json!([{
            "name": "Outer", "kind": 23,
            "range": {"start": {"line": 0, "character": 0}, "end": {"line": 9, "character": 1}},
            "selectionRange": {"start": {"line": 0, "character": 7}, "end": {"line": 0, "character": 12}},
            "children": [{
                "name": "inner", "kind": 12,
                "range": {"start": {"line": 2, "character": 4}, "end": {"line": 4, "character": 5}},
                "selectionRange": {"start": {"line": 2, "character": 7}, "end": {"line": 2, "character": 12}}
            }]
        }]);
        let symbols = flatten_symbols(serde_json::from_value(json).ok());
        assert_eq!(symbols.len(), 2);
        assert_eq!((symbols[1].depth, symbols[1].line, symbols[1].detail.as_str()), (1, 3, "function"));
        assert_eq!(symbols[0].detail, "type");
    }
}
