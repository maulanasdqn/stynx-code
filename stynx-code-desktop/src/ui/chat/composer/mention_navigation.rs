use gpui_kit::component::input::{MoveDown, MoveUp};
use gpui_kit::{App, Context, Window};

use crate::state::mentions;

use super::Composer;

impl Composer {
    pub(super) fn suggestions(&self, cx: &App) -> Vec<String> {
        let text = self.input.read(cx).value();
        let Some(query) = mentions::current(&text) else { return Vec::new() };
        let index = self.app.read(cx).file_index();
        mentions::suggestions(&index, query).into_iter().cloned().collect()
    }

    pub(super) fn selected_mention(&self, cx: &App) -> Option<String> {
        let suggestions = self.suggestions(cx);
        suggestions.get(self.mention_index.min(suggestions.len().saturating_sub(1))).cloned()
    }

    pub(super) fn apply_mention(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        self.set_text(mentions::apply(&text, path), window, cx);
    }

    pub(super) fn on_up(&mut self, _: &MoveUp, window: &mut Window, cx: &mut Context<Self>) {
        let suggestions = self.suggestions(cx);
        if !suggestions.is_empty() {
            self.mention_index = self.mention_index.saturating_sub(1);
            cx.notify();
            return;
        }
        let current = self.input.read(cx).value().to_string();
        match self.chat.update(cx, |chat, _| chat.history_up(&current)) {
            Some(previous) => self.set_text(previous, window, cx),
            None => cx.propagate(),
        }
    }

    pub(super) fn on_down(&mut self, _: &MoveDown, window: &mut Window, cx: &mut Context<Self>) {
        let suggestions = self.suggestions(cx);
        if !suggestions.is_empty() {
            self.mention_index = (self.mention_index + 1).min(suggestions.len() - 1);
            cx.notify();
            return;
        }
        match self.chat.update(cx, |chat, _| chat.history_down()) {
            Some(next) => self.set_text(next, window, cx),
            None => cx.propagate(),
        }
    }
}
