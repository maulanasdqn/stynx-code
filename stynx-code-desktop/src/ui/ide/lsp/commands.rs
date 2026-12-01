use gpui_kit::component::input::EditorState;
use gpui_kit::{App, Context, Entity, Window};
use lsp_types::{DocumentSymbolResponse, TextEdit};
use serde_json::{Value, json};

use super::symbols::{flatten_symbols, show_symbols};
use super::{LspBridge, Manager};
use crate::runtime;

impl LspBridge {
    fn active_document(&self, cx: &App) -> Option<(String, Entity<EditorState>)> {
        let tab = self.ide.read(cx).active_tab()?;
        Some((tab.path.clone(), tab.document()?.editor.clone()))
    }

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
