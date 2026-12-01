use gpui_kit::{Context, PathPromptOptions};

use crate::runtime;
use crate::state::references::{self, Reference};

use super::ChatState;
use super::file_changes::read_capped;

const MAX_FETCH_BYTES: usize = 2 * 1024 * 1024;

impl ChatState {
    pub fn references(&self) -> &[Reference] {
        &self.references
    }

    pub fn pick_references(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Add Reference".into()),
        });
        cx.spawn(async move |this, cx| {
            let paths = picked.await.ok().and_then(Result::ok).flatten().unwrap_or_default();
            let docs = runtime::run_blocking(move || {
                Ok(paths
                    .iter()
                    .map(|path| {
                        let path = path.to_string_lossy().to_string();
                        let text = read_capped(&path)
                            .map(|text| references::truncate(&text))
                            .unwrap_or_default();
                        let text = if references::is_binary(&text) { String::new() } else { text };
                        (path, text)
                    })
                    .collect::<Vec<_>>())
            })
            .await
            .unwrap_or_default();
            this.update(cx, |chat, cx| {
                for (path, text) in docs {
                    chat.push_reference(path, text, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn add_reference_url(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        if !references::is_url(text) {
            return false;
        }
        let url = text.trim().to_string();
        let name = url.split('/').rfind(|part| !part.is_empty()).unwrap_or(&url).to_string();
        self.set_status(format!("Fetching {name}…"), cx);
        cx.spawn(async move |this, cx| {
            let fetched = runtime::run(fetch_reference(url.clone())).await;
            this.update(cx, |chat, cx| match fetched {
                Ok(text) => {
                    chat.push_reference(url, references::truncate(&text), cx);
                    if chat.app.read(cx).status().starts_with("Fetching") {
                        chat.set_status("Ready", cx);
                    }
                }
                Err(_) => chat.set_status("Fetch failed", cx),
            })
            .ok();
        })
        .detach();
        true
    }

    fn push_reference(&mut self, path: String, text: String, cx: &mut Context<Self>) {
        let id = self.next_id();
        let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or(&path).to_string();
        self.references.push(Reference { id, name, path, text });
        self.references_dirty = true;
        cx.notify();
    }

    pub fn remove_reference(&mut self, id: u64, cx: &mut Context<Self>) {
        self.references.retain(|doc| doc.id != id);
        self.references_dirty = true;
        cx.notify();
    }
}

async fn fetch_reference(url: String) -> Result<String, String> {
    let response = reqwest::get(&url).await.map_err(|error| error.to_string())?;
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    let body = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_FETCH_BYTES)]).to_string();
    Ok(if content_type.contains("html") { references::strip_html(&body) } else { body })
}
