use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point as GridPoint, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use gpui_kit::component::input::{Copy, Paste, SelectAll};
use gpui_kit::{App, ClipboardItem, Context, KeyDownEvent, Window};

use super::super::keys::{self, ClipboardShortcut};
use super::TerminalView;

impl TerminalView {
    fn write_input(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        if self.exited {
            return;
        }
        self.term.scroll_display(Scroll::Bottom);
        self.pty.write(bytes);
        cx.notify();
    }

    pub(super) fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match keys::match_clipboard_shortcut(&event.keystroke) {
            Some(ClipboardShortcut::Copy) => {
                self.copy_selection(cx);
            }
            Some(ClipboardShortcut::Paste) => self.paste_clipboard(cx),
            None => match keys::encode_key(&event.keystroke, *self.term.mode(), window.capslock().on) {
                Some(bytes) => self.write_input(&bytes, cx),
                None => return,
            },
        }
        cx.stop_propagation();
    }

    pub(super) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.copy_selection(cx) {
            cx.propagate();
        }
    }

    fn copy_selection(&self, cx: &mut App) -> bool {
        let Some(text) = self.term.selection_to_string().filter(|text| !text.is_empty()) else {
            return false;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }

    pub(super) fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        self.paste_clipboard(cx);
    }

    fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else { return };
        let bytes = keys::paste_bytes(&text, self.term.mode().contains(TermMode::BRACKETED_PASTE));
        self.write_input(&bytes, cx);
    }

    pub(super) fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        let start = GridPoint::new(self.term.topmost_line(), Column(0));
        let mut selection = Selection::new(SelectionType::Lines, start, Side::Left);
        selection.update(GridPoint::new(self.term.bottommost_line(), self.term.last_column()), Side::Right);
        self.term.selection = Some(selection);
        cx.notify();
    }
}
