use gpui_kit::component::input::{EditorState, InputEvent};
use gpui_kit::{AppContext as _, Context, Entity, Subscription, Window};

use stynx_remote::workspace::FileContent;

use super::{Document, IdeEvent, IdeState, Tab, TabContent, detect_language, extract_name};

impl IdeState {
    pub fn set_active(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.tabs.iter().any(|tab| tab.key == key) {
            self.active = Some(key.to_string());
            cx.notify();
        }
    }

    pub(super) fn rename_tab(&mut self, from: &str, to: &str, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == from) else { return };
        tab.key = to.to_string();
        tab.path = to.to_string();
        tab.name = extract_name(to).to_string();
        if let TabContent::Text(document) = &tab.content {
            let language = detect_language(to);
            document.editor.update(cx, |editor, cx| editor.set_highlighter(language, cx));
            cx.emit(IdeEvent::DocumentClosed { path: from.to_string() });
            cx.emit(IdeEvent::DocumentOpened { path: to.to_string() });
        }
        if self.active.as_deref() == Some(from) {
            self.active = Some(to.to_string());
        }
        cx.notify();
    }

    pub fn open_file(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_file_at(path, None, window, cx);
    }

    pub fn open_file_at(
        &mut self,
        path: String,
        reveal: Option<(u32, u32)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tabs.iter().any(|tab| tab.key == path) {
            self.active = Some(path.clone());
            if let Some((line, column)) = reveal {
                cx.emit(IdeEvent::Reveal { path, line, column });
            }
            cx.notify();
            return;
        }
        let Some(workspace) = self.files.clone() else { return };
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let read = workspace.load_file(path.clone()).await;
            let _ = window_handle.update(cx, |_, window, cx| {
                this.update(cx, |ide, cx| match read {
                    Ok(file) => {
                        ide.insert_tab(path.clone(), file, window, cx);
                        if let Some((line, column)) = reveal {
                            cx.emit(IdeEvent::Reveal { path, line, column });
                        }
                    }
                    Err(error) => ide.set_message(error, cx),
                })
            });
        })
        .detach();
    }

    fn insert_tab(
        &mut self,
        path: String,
        file: FileContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tabs.iter().any(|tab| tab.key == path) {
            self.active = Some(path);
            cx.notify();
            return;
        }
        let content = if file.too_large {
            TabContent::Large
        } else if file.binary || file.content.is_none() {
            TabContent::Binary
        } else {
            let text = file.content.unwrap_or_default();
            let language = detect_language(&path);
            let editor = cx.new(|cx| {
                let mut editor = EditorState::new(window, cx).language(language);
                editor.set_value(text, window, cx);
                editor
            });
            let subscription = Self::subscribe_document(path.clone(), &editor, cx);
            TabContent::Text(Document {
                editor,
                fingerprint: file.fingerprint,
                disk_fingerprint: None,
                reloaded_text: None,
                version: 1,
                _subscription: subscription,
            })
        };
        self.push_tab(build_tab(&path, content), cx);
    }

    fn subscribe_document(
        path: String,
        editor: &Entity<EditorState>,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe(editor, move |ide, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                ide.on_document_changed(&path, cx);
            }
        })
    }

    fn push_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        let is_text = matches!(tab.content, TabContent::Text(_));
        let path = tab.path.clone();
        self.tabs.push(tab);
        self.active = Some(path.clone());
        if is_text {
            cx.emit(IdeEvent::DocumentOpened { path });
        }
        cx.notify();
    }

    fn on_document_changed(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.key == path) else { return };
        let mut is_reload = false;
        if let TabContent::Text(document) = &mut tab.content {
            document.version += 1;
            if let Some(reloaded) = document.reloaded_text.take() {
                is_reload = document.editor.read(cx).value().as_ref() == reloaded.as_str();
            }
        }
        if !is_reload && !tab.dirty {
            tab.dirty = true;
            cx.notify();
        }
        cx.emit(IdeEvent::DocumentChanged { path: path.to_string() });
    }

    pub fn close_tab(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        if self.tabs.iter().any(|tab| tab.key == key && tab.dirty) {
            return false;
        }
        self.remove_tab(key, cx);
        true
    }

    pub fn remove_tab(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(index) = self.tabs.iter().position(|tab| tab.key == key) else { return };
        let tab = self.tabs.remove(index);
        if tab.document().is_some() {
            cx.emit(IdeEvent::DocumentClosed { path: tab.path.clone() });
        }
        if self.active.as_deref() == Some(key) {
            self.active = self
                .tabs
                .get(index.min(self.tabs.len().saturating_sub(1)))
                .map(|tab| tab.key.clone());
        }
        cx.notify();
    }
}

fn build_tab(path: &str, content: TabContent) -> Tab {
    Tab {
        key: path.to_string(),
        name: extract_name(path).to_string(),
        path: path.to_string(),
        content,
        dirty: false,
        conflict: false,
    }
}
