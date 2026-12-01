use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::tui::dialogs::{open_command_palette, open_file_mention, open_model_picker, open_session_list};
use crate::tui::state::AppState;

use super::paste::paste_clipboard;
use super::slash_commands::update_suggestion;
use super::{EventRouter, UiAction, scroll_down, scroll_up};

impl EventRouter {
    pub(super) fn apply_input_key(key: KeyEvent, state: &mut AppState) -> UiAction {
        match (key.code, key.modifiers) {
            (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
                state.modal.open_quit_confirm();
                UiAction::None
            }
            (KeyCode::Char('p'), KeyModifiers::CONTROL) => {
                open_command_palette(state);
                UiAction::None
            }
            (KeyCode::Char('s'), KeyModifiers::CONTROL) => {
                open_session_list(state);
                UiAction::None
            }
            (KeyCode::Char('m'), KeyModifiers::CONTROL) => {
                open_model_picker(state);
                UiAction::None
            }
            (KeyCode::Char('t'), KeyModifiers::CONTROL) => {
                state.diff_panel.focused = !state.diff_panel.focused;
                UiAction::None
            }
            (KeyCode::Char('v'), KeyModifiers::CONTROL) => {
                paste_clipboard(state);
                update_suggestion(state);
                UiAction::None
            }
            (KeyCode::Esc, _) => {
                if state.is_streaming || state.is_pending {
                    return UiAction::Interrupt;
                }
                if !state.input.slash_matches.is_empty() {
                    state.input.slash_matches.clear();
                    state.input.slash_selected = 0;
                    return UiAction::None;
                }
                UiAction::None
            }
            (KeyCode::BackTab, _) => UiAction::CyclePermissionMode,
            (KeyCode::Tab, _) => { state.input.complete_suggestion(); UiAction::None }
            (KeyCode::Enter, m) if m.contains(KeyModifiers::SHIFT)
                || m.contains(KeyModifiers::ALT)
                || m.contains(KeyModifiers::CONTROL) =>
            {
                state.input.insert_char('\n'); UiAction::None
            }
            (KeyCode::Char('j'), KeyModifiers::CONTROL) => {
                state.input.insert_char('\n'); UiAction::None
            }
            (KeyCode::Enter, _) => {
                if !state.input.slash_matches.is_empty() {
                    let i = state.input.slash_selected.min(state.input.slash_matches.len() - 1);
                    let cmd = state.input.slash_matches[i].0.clone();
                    state.input.buffer = format!("{cmd} ");
                    state.input.cursor_pos = state.input.buffer.len();
                    state.input.slash_matches.clear();
                    state.input.slash_selected = 0;
                    state.input.suggestion.clear();
                    return UiAction::None;
                }
                let cursor = state.input.cursor_pos.min(state.input.buffer.len());
                if state.input.buffer[..cursor].ends_with('\\') {
                    state.input.buffer.replace_range(cursor - 1..cursor, "\n");
                    return UiAction::None;
                }
                let display = state.input.buffer.trim().to_string();
                if display.is_empty() { return UiAction::None; }
                let real = state.input.expand_for_submit().trim().to_string();
                state.input.push_history(display);
                state.input.clear();
                UiAction::Submit(real)
            }
            (KeyCode::Backspace, _) => {
                state.input.delete_char(); update_suggestion(state); UiAction::None
            }
            (KeyCode::Delete, _) => {
                state.input.delete_char_forward(); update_suggestion(state); UiAction::None
            }
            (KeyCode::Left, KeyModifiers::ALT) => { state.input.move_word_left(); UiAction::None }
            (KeyCode::Right, KeyModifiers::ALT) => { state.input.move_word_right(); UiAction::None }
            (KeyCode::Left, _) => { state.input.move_cursor_left(); UiAction::None }
            (KeyCode::Right, _) => {
                if state.input.cursor_pos == state.input.buffer.len() && !state.input.suggestion.is_empty() {
                    state.input.complete_suggestion();
                } else {
                    state.input.move_cursor_right();
                }
                UiAction::None
            }
            (KeyCode::Home, _) | (KeyCode::Char('a'), KeyModifiers::CONTROL) => {
                state.input.cursor_pos = 0; UiAction::None
            }
            (KeyCode::End, _) | (KeyCode::Char('e'), KeyModifiers::CONTROL) => {
                state.input.cursor_pos = state.input.buffer.len(); UiAction::None
            }
            (KeyCode::Char('u'), KeyModifiers::CONTROL) => {
                state.input.clear(); update_suggestion(state); UiAction::None
            }
            (KeyCode::Char('w'), KeyModifiers::CONTROL) => {
                state.input.move_word_left(); update_suggestion(state); UiAction::None
            }
            (KeyCode::Up, KeyModifiers::SHIFT) => { state.input.history_previous(); UiAction::None }
            (KeyCode::Down, KeyModifiers::SHIFT) => { state.input.history_next(); UiAction::None }
            (KeyCode::Char('u'), m) if m.contains(KeyModifiers::CONTROL) && m.contains(KeyModifiers::ALT) => {
                scroll_up(state, 10); UiAction::None
            }
            (KeyCode::Char('d'), m) if m.contains(KeyModifiers::CONTROL) && m.contains(KeyModifiers::ALT) => {
                scroll_down(state, 10); UiAction::None
            }
            (KeyCode::Up, _) => {
                if !state.input.slash_matches.is_empty() {
                    let len = state.input.slash_matches.len();
                    state.input.slash_selected = if state.input.slash_selected == 0 {
                        len - 1
                    } else {
                        state.input.slash_selected - 1
                    };
                } else if state.input.buffer.is_empty() {
                    scroll_up(state, 3);
                } else if state.input.line_count() > 1 && state.input.cursor_up_line() {

                } else {
                    state.input.history_previous();
                }
                UiAction::None
            }
            (KeyCode::Down, _) => {
                if !state.input.slash_matches.is_empty() {
                    let len = state.input.slash_matches.len();
                    state.input.slash_selected = (state.input.slash_selected + 1) % len;
                } else if state.input.buffer.is_empty() {
                    scroll_down(state, 3);
                } else if state.input.line_count() > 1 && state.input.cursor_down_line() {

                } else {
                    state.input.history_next();
                }
                UiAction::None
            }
            (KeyCode::PageUp, _) => { scroll_up(state, 20); UiAction::None }
            (KeyCode::PageDown, _) => { scroll_down(state, 20); UiAction::None }
            (KeyCode::Char('@'), KeyModifiers::NONE | KeyModifiers::SHIFT) => {
                state.input.insert_char('@');
                update_suggestion(state);
                open_file_mention(state);
                UiAction::None
            }
            (KeyCode::Char(c), KeyModifiers::NONE | KeyModifiers::SHIFT) => {
                state.input.insert_char(c); update_suggestion(state); UiAction::None
            }
            _ => UiAction::None,
        }
    }
}
