use std::path::PathBuf;

use anyhow::{Result, anyhow};
use gpui_kit::component::input::{CompletionProvider, DefinitionProvider, HoverProvider, Rope, RopeExt as _};
use gpui_kit::{App, AppContext as _, Task, WeakEntity, Window};
use lsp_types::{CompletionContext, CompletionResponse, GotoDefinitionResponse, Hover, LocationLink};
use serde_json::Value;

use super::Registry;
use crate::application::lsp::uri::from_uri;
use crate::runtime;
use crate::state::ide::IdeState;

pub(super) struct DocumentProvider {
    pub(super) registry: Registry,
    pub(super) path: String,
    pub(super) ide: WeakEntity<IdeState>,
    pub(super) root: Option<PathBuf>,
}

impl DocumentProvider {
    fn send_request_at(&self, text: &Rope, offset: usize, method: &'static str, cx: &mut App) -> Task<Result<Value>> {
        let position = text.offset_to_position(offset);
        let text = text.to_string();
        let version = self
            .ide
            .upgrade()
            .and_then(|ide| ide.read(cx).find_document(&self.path).map(|document| document.version))
            .unwrap_or(1);
        let registry = self.registry.clone();
        let path = self.path.clone();
        let request = runtime::spawn(async move {
            let target = match registry.lock().await.as_mut() {
                Some(registry) => {
                    registry.notify_change(&path, &text, version).await?;
                    registry.resolve_target(&path).await
                }
                None => None,
            };
            match target {
                Some(target) => target.send_request_at(method, position.line, position.character).await,
                None => Ok(Value::Null),
            }
        });
        cx.background_spawn(async move {
            request.await.map_err(|error| anyhow!(error.to_string()))?.map_err(|error| anyhow!(error))
        })
    }

    pub(super) fn show_document(&self, params: &lsp_types::ShowDocumentParams, window: &mut Window, cx: &mut App) -> bool {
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
    // ste-ignore: C3.1
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let request = self.send_request_at(text, offset, "textDocument/completion", cx);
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
    // ste-ignore: C3.1
    fn hover(&self, text: &Rope, offset: usize, _window: &mut Window, cx: &mut App) -> Task<Result<Option<Hover>>> {
        let request = self.send_request_at(text, offset, "textDocument/hover", cx);
        cx.background_spawn(async move {
            let value = request.await?;
            Ok(serde_json::from_value::<Option<Hover>>(value).ok().flatten())
        })
    }
}

impl DefinitionProvider for DocumentProvider {
    // ste-ignore: C3.1
    fn definitions(
        &self,
        text: &Rope,
        offset: usize,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Vec<LocationLink>>> {
        let request = self.send_request_at(text, offset, "textDocument/definition", cx);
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
