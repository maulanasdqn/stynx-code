use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::tui::dialogs::{open_command_palette, open_file_mention, open_model_picker, open_session_list};
use crate::tui::state::AppState;

use super::paste::paste_clipboard;
use super::slash_commands::update_suggestion;
use super::{EventRouter, UiAction, scroll_down, scroll_up};

impl EventRouter {
    pub(super) fn apply_input_key(key: KeyEvent, state: &mut AppState) -> UiAction {
        match (key.code, key.modifiers) {
            (KeyCode::Char(character), modifiers) => apply_char_key(character, modifiers, state),
            (KeyCode::Esc, _) => apply_escape_key(state),
            (KeyCode::BackTab, _) => UiAction::CyclePermissionMode,
            (KeyCode::Tab, _) => { state.input.complete_suggestion(); UiAction::None }
            (KeyCode::Enter, modifiers) => apply_enter_key(modifiers, state),
            (KeyCode::Backspace, _) => {
                state.input.delete_char(); update_suggestion(state); UiAction::None
            }
            (KeyCode::Delete, _) => {
                state.input.delete_char_forward(); update_suggestion(state); UiAction::None
            }
            (KeyCode::Left, KeyModifiers::ALT) => { state.input.move_word_left(); UiAction::None }
            (KeyCode::Right, KeyModifiers::ALT) => { state.input.move_word_right(); UiAction::None }
            (KeyCode::Left, _) => { state.input.move_cursor_left(); UiAction::None }
            (KeyCode::Right, _) => apply_right_key(state),
            (KeyCode::Home, _) => {
                state.input.cursor_pos = 0; UiAction::None
            }
            (KeyCode::End, _) => {
                state.input.cursor_pos = state.input.buffer.len(); UiAction::None
            }
            (KeyCode::Up, KeyModifiers::SHIFT) => { state.input.history_previous(); UiAction::None }
            (KeyCode::Down, KeyModifiers::SHIFT) => { state.input.history_next(); UiAction::None }
            (KeyCode::Up, _) => apply_up_key(state),
            (KeyCode::Down, _) => apply_down_key(state),
            (KeyCode::PageUp, _) => { scroll_up(state, 20); UiAction::None }
            (KeyCode::PageDown, _) => { scroll_down(state, 20); UiAction::None }
            _ => UiAction::None,
        }
    }
}

fn apply_char_key(character: char, modifiers: KeyModifiers, state: &mut AppState) -> UiAction {
    match (character, modifiers) {
        ('c', KeyModifiers::CONTROL) => {
            state.modal.open_quit_confirm();
            UiAction::None
        }
        ('p', KeyModifiers::CONTROL) => {
            open_command_palette(state);
            UiAction::None
        }
        ('s', KeyModifiers::CONTROL) => {
            open_session_list(state);
            UiAction::None
        }
        ('m', KeyModifiers::CONTROL) => {
            open_model_picker(state);
            UiAction::None
        }
        ('t', KeyModifiers::CONTROL) => {
            state.diff_panel.focused = !state.diff_panel.focused;
            UiAction::None
        }
        ('v', KeyModifiers::CONTROL) => {
            paste_clipboard(state);
            update_suggestion(state);
            UiAction::None
        }
        _ => apply_edit_char_key(character, modifiers, state),
    }
}

fn apply_edit_char_key(character: char, modifiers: KeyModifiers, state: &mut AppState) -> UiAction {
    let is_control_alt = modifiers.contains(KeyModifiers::CONTROL) && modifiers.contains(KeyModifiers::ALT);
    match (character, modifiers) {
        ('j', KeyModifiers::CONTROL) => {
            state.input.insert_char('\n'); UiAction::None
        }
        ('a', KeyModifiers::CONTROL) => {
            state.input.cursor_pos = 0; UiAction::None
        }
        ('e', KeyModifiers::CONTROL) => {
            state.input.cursor_pos = state.input.buffer.len(); UiAction::None
        }
        ('u', KeyModifiers::CONTROL) => {
            state.input.clear(); update_suggestion(state); UiAction::None
        }
        ('w', KeyModifiers::CONTROL) => {
            state.input.move_word_left(); update_suggestion(state); UiAction::None
        }
        ('u', _) if is_control_alt => {
            scroll_up(state, 10); UiAction::None
        }
        ('d', _) if is_control_alt => {
            scroll_down(state, 10); UiAction::None
        }
        ('@', KeyModifiers::NONE | KeyModifiers::SHIFT) => {
            state.input.insert_char('@');
            update_suggestion(state);
            open_file_mention(state);
            UiAction::None
        }
        (typed, KeyModifiers::NONE | KeyModifiers::SHIFT) => {
            state.input.insert_char(typed); update_suggestion(state); UiAction::None
        }
        _ => UiAction::None,
    }
}

fn apply_escape_key(state: &mut AppState) -> UiAction {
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

fn apply_enter_key(modifiers: KeyModifiers, state: &mut AppState) -> UiAction {
    if modifiers.contains(KeyModifiers::SHIFT)
        || modifiers.contains(KeyModifiers::ALT)
        || modifiers.contains(KeyModifiers::CONTROL)
    {
        state.input.insert_char('\n'); return UiAction::None;
    }
    if !state.input.slash_matches.is_empty() {
        select_slash_match(state);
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

fn select_slash_match(state: &mut AppState) {
    let i = state.input.slash_selected.min(state.input.slash_matches.len() - 1);
    let cmd = state.input.slash_matches[i].0.clone();
    state.input.buffer = format!("{cmd} ");
    state.input.cursor_pos = state.input.buffer.len();
    state.input.slash_matches.clear();
    state.input.slash_selected = 0;
    state.input.suggestion.clear();
}

fn apply_right_key(state: &mut AppState) -> UiAction {
    if state.input.cursor_pos == state.input.buffer.len() && !state.input.suggestion.is_empty() {
        state.input.complete_suggestion();
    } else {
        state.input.move_cursor_right();
    }
    UiAction::None
}

fn apply_up_key(state: &mut AppState) -> UiAction {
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

fn apply_down_key(state: &mut AppState) -> UiAction {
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
