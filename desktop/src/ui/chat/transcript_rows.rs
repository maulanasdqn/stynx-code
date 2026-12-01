use std::rc::Rc;

use gpui_kit::Context;

use super::feed::ToggleRow;
use super::{ChatView, Trailing};

impl ChatView {
    pub(super) fn sync_rows(&mut self, cx: &mut Context<Self>) {
        let chat = self.chat.read(cx);
        let feed_len = chat.feed().len();
        let mut trailing = Vec::new();
        if chat.permission().is_some() || chat.question().is_some() {
            trailing.push(Trailing::Prompts);
        }
        if chat.awaiting_first_token() {
            trailing.push(Trailing::Typing);
        }
        let total = feed_len + trailing.len();
        let previous = self.rows;
        let generation = chat.generation();
        let replaced = generation != self.generation;
        self.generation = generation;
        self.scroller.update(cx, |scroller, cx| {
            if replaced || (total < previous && feed_len == 0) {
                scroller.reset(total, cx);
            } else if total < previous {
                scroller.splice(total..previous, 0, cx);
            } else if total > previous {
                scroller.append(total - previous, cx);
            }
            let tail_from = previous.min(total).saturating_sub(trailing.len() + 2);
            if total > 0 {
                scroller.remeasure_items(tail_from..total, cx);
            }
        });
        self.rows = total;
        self.trailing = trailing;
        cx.notify();
    }

    pub(super) fn toggle_row(&self) -> ToggleRow {
        let feed_ui = self.feed_ui.clone();
        let scroller = self.scroller.clone();
        let chat = self.chat.clone();
        Rc::new(move |id, cx| {
            feed_ui.update(cx, |ui, cx| {
                if !ui.expanded.remove(&id) {
                    ui.expanded.insert(id);
                }
                cx.notify();
            });
            let index = chat.read(cx).feed().iter().position(|item| item.id == id);
            if let Some(index) = index {
                scroller.update(cx, |scroller, cx| {
                    scroller.remeasure_items(index..index + 1, cx);
                });
            }
        })
    }
}
