mod input_keys;
mod modal_keys;
mod paste;
mod select_keys;
mod slash_commands;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEventKind};

use crate::state::{AppState, PermissionChoice};

use paste::sanitize_paste;

#[derive(Debug, Clone)]
pub enum UiAction {
    Submit(String),
    CyclePermissionMode,
    Quit,
    SelectModel(String),
    SelectSession(String),
    PermissionDecision(PermissionChoice),
    RunCommand(String),
    ToggleSidebar,
    InputConfirmed { kind: crate::state::InputKind, value: String },
    Interrupt,
    None,
}

fn scroll_up(state: &mut AppState, n: usize) {
    state.conversation.auto_scroll = false;
    state.conversation.scroll_offset = state.conversation.scroll_offset.saturating_sub(n);
}

fn scroll_down(state: &mut AppState, n: usize) {
    let next = state.conversation.scroll_offset.saturating_add(n);
    if next >= state.conversation.total_lines {
        state.conversation.auto_scroll = true;
    } else {
        state.conversation.scroll_offset = next;
    }
}

pub struct EventRouter;

impl EventRouter {
    pub fn new() -> Self { Self }

    pub fn apply_event(event: Event, state: &mut AppState) -> UiAction {
        match event {
            Event::Mouse(m) => {
                match m.kind {
                    MouseEventKind::ScrollUp => scroll_up(state, 3),
                    MouseEventKind::ScrollDown => scroll_down(state, 3),
                    _ => {}
                }
                return UiAction::None;
            }
            Event::Paste(text) => {
                let text = sanitize_paste(&text);
                if text.is_empty() { return UiAction::None; }
                if text.len() > 200 || text.matches('\n').count() > 4 {
                    let lines = text.lines().count().max(1);
                    let chars = text.chars().count();
                    let token = format!("[Pasted {lines} lines, {chars} chars]");
                    for c in token.chars() {
                        state.input.insert_char(c);
                    }
                    state.input.pasted_buffer = Some(text);
                } else {
                    for c in text.chars() {
                        state.input.insert_char(c);
                    }
                }
                return UiAction::None;
            }
            Event::Key(key) => {
                if key.kind != KeyEventKind::Press { return UiAction::None; }
                if state.modal.active.is_some() { return Self::apply_modal_key(key, state); }
                if state.diff_panel.focused && !key.modifiers.contains(KeyModifiers::CONTROL) {
                    return Self::apply_diff_panel_key(key, state);
                }
                Self::apply_input_key(key, state)
            }
            _ => UiAction::None,
        }
    }

    fn apply_diff_panel_key(key: KeyEvent, state: &mut AppState) -> UiAction {
        let panel = &mut state.diff_panel;
        match key.code {
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left => panel.focused = false,
            KeyCode::Up | KeyCode::Char('k') => panel.scroll = panel.scroll.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => panel.scroll = panel.scroll.saturating_add(1),
            KeyCode::PageUp => panel.scroll = panel.scroll.saturating_sub(10),
            KeyCode::PageDown => panel.scroll = panel.scroll.saturating_add(10),
            KeyCode::Char('g') => panel.scroll = 0,
            KeyCode::Char('G') => panel.scroll = usize::MAX,
            _ => {}
        }
        UiAction::None
    }
}

impl Default for EventRouter {
    fn default() -> Self { Self }
}
