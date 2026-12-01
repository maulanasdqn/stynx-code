use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::tui::dialogs::{open_model_picker, open_session_list};
use crate::tui::state::{AppState, ModalKind, SelectKind, filter_options};

use super::UiAction;

pub(super) fn apply_select_key(key: KeyEvent, state: &mut AppState) -> UiAction {
    let Some(ModalKind::Select { query, selected, .. }) = state.modal.active.as_mut() else {
        return UiAction::None;
    };
    match (key.code, key.modifiers) {
        (KeyCode::Esc, _) | (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
            state.modal.close();
            UiAction::None
        }
        (KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown, _) => {
            move_select_cursor(key.code, state);
            UiAction::None
        }
        (KeyCode::Backspace, _) => {
            query.pop();
            *selected = 0;
            UiAction::None
        }
        (KeyCode::Char(c), KeyModifiers::NONE | KeyModifiers::SHIFT) => {
            query.push(c);
            *selected = 0;
            UiAction::None
        }
        (KeyCode::Enter, _) => resolve_selection(state),
        _ => UiAction::None,
    }
}

fn move_select_cursor(code: KeyCode, state: &mut AppState) {
    let Some(ModalKind::Select { query, options, selected, .. }) = state.modal.active.as_mut() else {
        return;
    };
    match code {
        KeyCode::Up => {
            let len = filter_options(options, query).len();
            if len > 0 {
                *selected = if *selected == 0 { len - 1 } else { *selected - 1 };
            }
        }
        KeyCode::Down => {
            let len = filter_options(options, query).len();
            if len > 0 {
                *selected = (*selected + 1) % len;
            }
        }
        KeyCode::PageUp => {
            *selected = selected.saturating_sub(10);
        }
        KeyCode::PageDown => {
            let len = filter_options(options, query).len();
            if len > 0 {
                *selected = (*selected + 10).min(len - 1);
            }
        }
        _ => {}
    }
}

fn resolve_selection(state: &mut AppState) -> UiAction {
    let Some(ModalKind::Select { query, options, selected, kind, .. }) = state.modal.active.as_mut() else {
        return UiAction::None;
    };
    let filtered = filter_options(options, query);
    let Some(&orig) = filtered.get(*selected) else {
        state.modal.close();
        return UiAction::None;
    };
    let value = options[orig].value.clone();
    let kind = *kind;
    state.modal.close();
    apply_selection(state, kind, value)
}

fn apply_selection(state: &mut AppState, kind: SelectKind, value: String) -> UiAction {
    match kind {
        SelectKind::CommandPalette => dispatch_palette(state, &value),
        SelectKind::ModelPicker => UiAction::SelectModel(value),
        SelectKind::SessionList => {
            if value == "__empty__" {
                UiAction::None
            } else {
                UiAction::SelectSession(value)
            }
        }
        SelectKind::Help => UiAction::None,
        SelectKind::SkillPicker => {
            if let Some(name) = value.strip_prefix("skill:") {
                state.input.buffer = format!("/{name} ");
                state.input.cursor_pos = state.input.buffer.len();
            }
            UiAction::None
        }
        SelectKind::FileMention => {
            if value != "__empty__" {
                for c in value.chars() {
                    state.input.insert_char(c);
                }
                state.input.insert_char(' ');
            }
            UiAction::None
        }
        SelectKind::ThemePicker => {
            if crate::tui::theme::set_theme(&value) {
                state.toasts.show_success(format!("theme → {value}"));
            }
            UiAction::None
        }
    }
}

fn dispatch_palette(state: &mut AppState, command: &str) -> UiAction {
    match command {
        "session.list" => { open_session_list(state); UiAction::None }
        "session.new" => UiAction::RunCommand("session.new".into()),
        "session.compact" => UiAction::RunCommand("session.compact".into()),
        "session.export" => UiAction::RunCommand("session.export".into()),
        "session.rename" => UiAction::RunCommand("session.rename".into()),
        "status.show" => UiAction::RunCommand("status.show".into()),
        "skills.show" => UiAction::RunCommand("skills.show".into()),
        "model.list" => { open_model_picker(state); UiAction::None }
        "model.cycle_recent" => UiAction::RunCommand("model.cycle_recent".into()),
        "mode.cycle" => UiAction::CyclePermissionMode,
        "diff.focus" => {
            state.diff_panel.focused = true;
            UiAction::None
        }
        "theme.switch" => { crate::tui::dialogs::open_theme_picker(state); UiAction::None }
        "help.show" => UiAction::RunCommand("help.show".into()),
        "app.quit" => UiAction::Quit,
        _ => UiAction::None,
    }
}
