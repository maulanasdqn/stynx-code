use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::tui::state::{AppState, InputKind, ModalKind, PermissionChoice, QaOutcome};

use super::select_keys::apply_select_key;
use super::{EventRouter, UiAction};

impl EventRouter {
    pub(super) fn apply_modal_key(key: KeyEvent, state: &mut AppState) -> UiAction {
        match &state.modal.active {
            Some(ModalKind::QuitConfirm) => apply_quit_confirm_key(key, state),
            Some(ModalKind::Details { .. }) => apply_details_dialog_key(key, state),
            Some(ModalKind::Question(_)) => apply_question_key(key, state),
            Some(ModalKind::Input { .. }) => apply_input_modal_key(key, state),
            Some(ModalKind::Permission { .. }) => apply_permission_key(key, state),
            Some(ModalKind::Select { .. }) => apply_select_key(key, state),
            None => UiAction::None,
        }
    }
}

fn apply_quit_confirm_key(key: KeyEvent, state: &mut AppState) -> UiAction {
    match (key.code, key.modifiers) {
        (KeyCode::Char('y'), _) | (KeyCode::Char('Y'), _) | (KeyCode::Enter, _) => UiAction::Quit,
        _ => {
            state.modal.close();
            UiAction::None
        }
    }
}

fn apply_details_dialog_key(key: KeyEvent, state: &mut AppState) -> UiAction {
    match (key.code, key.modifiers) {
        (KeyCode::Esc, _) | (KeyCode::Enter, _) | (KeyCode::Char('q'), _) => {
            state.modal.close();
        }
        _ => {}
    }
    UiAction::None
}

fn apply_question_key(key: KeyEvent, state: &mut AppState) -> UiAction {
    let Some(ModalKind::Question(qa)) = state.modal.active.as_mut() else {
        return UiAction::None;
    };
    match (key.code, key.modifiers) {
        (KeyCode::Esc, _) | (KeyCode::Char('c'), KeyModifiers::CONTROL) => state.modal.close(),
        (KeyCode::Up, _) | (KeyCode::Char('p'), KeyModifiers::CONTROL) => qa.move_cursor(-1),
        (KeyCode::Down, _) | (KeyCode::Char('n'), KeyModifiers::CONTROL) => qa.move_cursor(1),
        (KeyCode::Right | KeyCode::Tab, _) => qa.select_question(qa.index + 1),
        (KeyCode::Left | KeyCode::BackTab, _) => qa.select_question(qa.index.saturating_sub(1)),
        (KeyCode::Backspace, _) if qa.on_other() => qa.backspace_other(),
        (KeyCode::Char(' '), _) if !qa.on_other() => {
            let cursor = qa.cursor;
            qa.toggle(cursor);
        }
        (KeyCode::Char(c), KeyModifiers::NONE) if !qa.on_other() && c.is_ascii_digit() && c != '0' => {
            let option = c as usize - '1' as usize;
            if option < qa.current().options.len() {
                qa.toggle(option);
                if !qa.current().multi_select {
                    if let QaOutcome::Done(value) = qa.confirm() {
                        state.modal.close();
                        return UiAction::InputConfirmed { kind: InputKind::AskUserQuestion, value };
                    }
                }
            }
        }
        (KeyCode::Char(c), KeyModifiers::NONE | KeyModifiers::SHIFT) if qa.on_other() => qa.append_other(c),
        (KeyCode::Enter, _) => {
            if let QaOutcome::Done(value) = qa.confirm() {
                state.modal.close();
                return UiAction::InputConfirmed { kind: InputKind::AskUserQuestion, value };
            }
        }
        _ => {}
    }
    UiAction::None
}

fn apply_input_modal_key(key: KeyEvent, state: &mut AppState) -> UiAction {
    let Some(ModalKind::Input { buffer, kind, .. }) = state.modal.active.as_mut() else {
        return UiAction::None;
    };
    match (key.code, key.modifiers) {
        (KeyCode::Esc, _) | (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
            state.modal.close();
            UiAction::None
        }
        (KeyCode::Enter, _) => {
            let value = buffer.trim().to_string();
            let k = *kind;
            state.modal.close();
            if value.is_empty() { return UiAction::None; }
            UiAction::InputConfirmed { kind: k, value }
        }
        (KeyCode::Backspace, _) => { buffer.pop(); UiAction::None }
        (KeyCode::Char('u'), KeyModifiers::CONTROL) => { buffer.clear(); UiAction::None }
        (KeyCode::Char(c), KeyModifiers::NONE | KeyModifiers::SHIFT) => {
            buffer.push(c);
            UiAction::None
        }
        _ => UiAction::None,
    }
}

fn apply_permission_key(key: KeyEvent, state: &mut AppState) -> UiAction {
    let Some(ModalKind::Permission { choice, .. }) = state.modal.active.as_mut() else {
        return UiAction::None;
    };
    match (key.code, key.modifiers) {
        (KeyCode::Esc, _) => {
            state.modal.close();
            UiAction::PermissionDecision(PermissionChoice::Reject)
        }
        (KeyCode::Left, _) | (KeyCode::Char('h'), _) => {
            *choice = get_previous_choice(*choice);
            UiAction::None
        }
        (KeyCode::Right, _) | (KeyCode::Char('l'), _) => {
            *choice = get_next_choice(*choice);
            UiAction::None
        }
        (KeyCode::Enter, _) => {
            let decision = *choice;
            state.modal.close();
            UiAction::PermissionDecision(decision)
        }
        (KeyCode::Char('y'), _) | (KeyCode::Char('Y'), _) => {
            state.modal.close();
            UiAction::PermissionDecision(PermissionChoice::Once)
        }
        (KeyCode::Char('a'), _) | (KeyCode::Char('A'), _) => {
            state.modal.close();
            UiAction::PermissionDecision(PermissionChoice::Always)
        }
        (KeyCode::Char('n'), _) | (KeyCode::Char('N'), _) => {
            state.modal.close();
            UiAction::PermissionDecision(PermissionChoice::Reject)
        }
        _ => UiAction::None,
    }
}

fn get_previous_choice(choice: PermissionChoice) -> PermissionChoice {
    match choice {
        PermissionChoice::Once => PermissionChoice::Reject,
        PermissionChoice::Always => PermissionChoice::Once,
        PermissionChoice::Reject => PermissionChoice::Always,
    }
}

fn get_next_choice(choice: PermissionChoice) -> PermissionChoice {
    match choice {
        PermissionChoice::Once => PermissionChoice::Always,
        PermissionChoice::Always => PermissionChoice::Reject,
        PermissionChoice::Reject => PermissionChoice::Once,
    }
}
