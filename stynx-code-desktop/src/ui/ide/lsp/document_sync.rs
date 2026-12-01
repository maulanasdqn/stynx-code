use std::rc::Rc;
use std::time::Duration;

use gpui_kit::Context;

use super::providers::DocumentProvider;
use super::{CHANGE_DEBOUNCE, LspBridge};
use crate::runtime;

impl LspBridge {
    pub(super) fn open(&mut self, path: String, cx: &mut Context<Self>) {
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

    pub(super) fn send_open(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(document) = self.ide.read(cx).document(&path) else { return };
        let text = document.editor.read(cx).value().to_string();
        self.opened.insert(path.clone());
        let manager = self.manager.clone();
        runtime::spawn(async move {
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

    pub(super) fn schedule_change(&mut self, path: String, cx: &mut Context<Self>) {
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

    pub(super) fn send_change(&mut self, path: &str, cx: &mut Context<Self>) {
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

    pub(super) fn notify_doc(&self, path: String, method: &'static str) {
        let manager = self.manager.clone();
        runtime::spawn(async move {
            if let Some(manager) = manager.lock().await.as_mut() {
                let _ = manager.notify_doc(&path, method).await;
            }
        });
    }
}
