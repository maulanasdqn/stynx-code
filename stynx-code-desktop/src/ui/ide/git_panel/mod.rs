mod row;
mod section;
mod view;

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::{App, AppContext as _, Context, Entity, Subscription, Window};

use crate::application::git::ops;
use crate::state::ide::{IdeState, extract_name};
use crate::ui::dialogs::confirm_destructive;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Conflicted,
    Staged,
    Unstaged,
}

pub struct GitPanel {
    ide: Entity<IdeState>,
    message: Entity<TextareaState>,
    _subscriptions: Vec<Subscription>,
}

impl GitPanel {
    pub fn new(ide: Entity<IdeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| {
            TextareaState::new(window, cx).auto_grow(2, 6).placeholder("Message (⌘↵ to commit)")
        });
        let subscriptions = vec![
            cx.observe(&ide, |_, _, cx| cx.notify()),
            cx.subscribe_in(&message, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { secondary: true, .. } => this.commit(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
        ];
        Self { ide, message, _subscriptions: subscriptions }
    }

    fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.message.read(cx).value().trim().to_string();
        if text.is_empty() || self.ide.read(cx).git().staged.is_empty() {
            return;
        }
        self.message.update(cx, |message, cx| message.set_value("", window, cx));
        self.ide.update(cx, |ide, cx| {
            ide.run_git_action(move |root| ops::commit(root, &text), cx);
            ide.set_message("Committed", cx);
        });
    }

    fn stage(ide: &Entity<IdeState>, paths: Vec<String>, cx: &mut App) {
        ide.update(cx, |ide, cx| ide.run_git_action(move |root| ops::stage(root, &paths), cx));
    }

    fn unstage(ide: &Entity<IdeState>, paths: Vec<String>, cx: &mut App) {
        ide.update(cx, |ide, cx| ide.run_git_action(move |root| ops::unstage(root, &paths), cx));
    }

    fn discard(ide: Entity<IdeState>, paths: Vec<String>, window: &mut Window, cx: &mut App) {
        let label = match paths.as_slice() {
            [one] => format!("\"{}\"", extract_name(one)),
            many => format!("{} files", many.len()),
        };
        confirm_destructive(
            window,
            cx,
            &format!("Discard changes in {label}?"),
            "Your uncommitted changes will be lost. Untracked files are deleted.",
            "Discard",
            move |cx| ide.update(cx, |ide, cx| ide.run_git_action(move |root| ops::discard(root, &paths), cx)),
        );
    }

    fn strip_workspace_prefix(prefix: &str, path: &str) -> Option<String> {
        if prefix.is_empty() {
            return Some(path.to_string());
        }
        path.strip_prefix(&format!("{prefix}/")).map(str::to_string)
    }
}
