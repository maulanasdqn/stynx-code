use std::collections::BTreeMap;

use gpui_kit::Context;

use super::IdeState;

#[derive(Clone, Debug)]
pub struct LspStatus {
    pub state: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub severity: u8,
    pub message: String,
    pub source: Option<String>,
    pub line: u32,
    pub column: u32,
}

impl IdeState {
    pub fn diagnostics(&self) -> &BTreeMap<String, Vec<Diagnostic>> {
        &self.diagnostics
    }

    pub fn lsp_status(&self) -> &BTreeMap<String, LspStatus> {
        &self.lsp_status
    }

    pub fn error_count(&self) -> usize {
        self.diagnostics.values().flatten().filter(|d| d.severity <= 1).count()
    }

    pub fn warning_count(&self) -> usize {
        self.diagnostics.values().flatten().filter(|d| d.severity == 2).count()
    }

    pub fn set_diagnostics(&mut self, path: String, diagnostics: Vec<Diagnostic>, cx: &mut Context<Self>) {
        if diagnostics.is_empty() {
            self.diagnostics.remove(&path);
        } else {
            self.diagnostics.insert(path, diagnostics);
        }
        cx.notify();
    }

    pub fn set_lsp_status(&mut self, server: String, status: LspStatus, cx: &mut Context<Self>) {
        if status.state == "stopped" {
            self.lsp_status.remove(&server);
        } else {
            self.lsp_status.insert(server, status);
        }
        cx.notify();
    }
}
