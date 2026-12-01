//! Mouse reports for programs that enable xterm mouse tracking (vim, htop,
//! tmux), in SGR or the legacy X10/UTF-8 encodings.

use alacritty_terminal::term::TermMode;
use gpui_kit::{Modifiers, MouseButton};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseReport {
    Press(MouseButton),
    Release(MouseButton),
    Drag(MouseButton),
    Motion,
    WheelUp,
    WheelDown,
}

/// The escape sequence for `report` at a zero-based viewport cell, or `None`
/// when the program has not asked for this kind of event or the position
/// cannot be encoded.
pub fn mouse_report(
    report: MouseReport,
    column: usize,
    line: usize,
    modifiers: Modifiers,
    mode: TermMode,
) -> Option<Vec<u8>> {
    let wanted = match report {
        MouseReport::Drag(_) => mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION),
        MouseReport::Motion => mode.contains(TermMode::MOUSE_MOTION),
        _ => mode.intersects(TermMode::MOUSE_MODE),
    };
    if !wanted {
        return None;
    }
    let held = 4 * modifiers.shift as u8 + 8 * modifiers.alt as u8 + 16 * modifiers.control as u8;
    let code = match report {
        MouseReport::Press(button) | MouseReport::Release(button) => button_code(button)?,
        MouseReport::Drag(button) => button_code(button)? + 32,
        MouseReport::Motion => 35,
        MouseReport::WheelUp => 64,
        MouseReport::WheelDown => 65,
    } + held;
    let release = matches!(report, MouseReport::Release(_));

    if mode.contains(TermMode::SGR_MOUSE) {
        let suffix = if release { 'm' } else { 'M' };
        return Some(format!("\x1b[<{code};{};{}{suffix}", column + 1, line + 1).into_bytes());
    }
    let utf8 = mode.contains(TermMode::UTF8_MOUSE);
    let mut bytes = b"\x1b[M".to_vec();
    bytes.push(32 + if release { 3 + held } else { code });
    push_coordinate(column, utf8, &mut bytes)?;
    push_coordinate(line, utf8, &mut bytes)?;
    Some(bytes)
}

fn button_code(button: MouseButton) -> Option<u8> {
    match button {
        MouseButton::Left => Some(0),
        MouseButton::Middle => Some(1),
        MouseButton::Right => Some(2),
        MouseButton::Navigate(_) => None,
    }
}

fn push_coordinate(position: usize, utf8: bool, bytes: &mut Vec<u8>) -> Option<()> {
    let value = 33 + position;
    if utf8 && value < 0x800 {
        let encoded = char::from_u32(value as u32)?;
        bytes.extend_from_slice(encoded.encode_utf8(&mut [0; 4]).as_bytes());
    } else {
        bytes.push(u8::try_from(value).ok()?);
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(report: MouseReport, column: usize, line: usize, mode: TermMode) -> Option<Vec<u8>> {
        mouse_report(report, column, line, Modifiers::default(), mode)
    }

    #[test]
    fn ignored_without_mouse_tracking() {
        assert_eq!(report(MouseReport::Press(MouseButton::Left), 0, 0, TermMode::default()), None);
        assert_eq!(report(MouseReport::WheelUp, 0, 0, TermMode::default()), None);
    }

    #[test]
    fn sgr_encoding() {
        let mode = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(report(MouseReport::Press(MouseButton::Left), 0, 0, mode).unwrap(), b"\x1b[<0;1;1M");
        assert_eq!(report(MouseReport::Release(MouseButton::Right), 4, 2, mode).unwrap(), b"\x1b[<2;5;3m");
        assert_eq!(report(MouseReport::WheelDown, 9, 9, mode).unwrap(), b"\x1b[<65;10;10M");
        let ctrl = mouse_report(MouseReport::Press(MouseButton::Middle), 0, 0, Modifiers::control(), mode);
        assert_eq!(ctrl.unwrap(), b"\x1b[<17;1;1M");
    }

    #[test]
    fn legacy_encoding() {
        let mode = TermMode::MOUSE_REPORT_CLICK;
        assert_eq!(report(MouseReport::Press(MouseButton::Left), 1, 2, mode).unwrap(), b"\x1b[M\x20\x22\x23");
        assert_eq!(report(MouseReport::Release(MouseButton::Left), 1, 2, mode).unwrap(), b"\x1b[M\x23\x22\x23");
        assert_eq!(report(MouseReport::WheelUp, 0, 0, mode).unwrap(), b"\x1b[M\x60\x21\x21");
        assert_eq!(report(MouseReport::Press(MouseButton::Left), 300, 0, mode), None);
        let utf8 = report(MouseReport::Press(MouseButton::Left), 300, 0, mode | TermMode::UTF8_MOUSE).unwrap();
        assert_eq!(utf8, [b"\x1b[M\x20".as_slice(), "\u{14d}".as_bytes(), b"\x21"].concat());
    }

    #[test]
    fn motion_needs_the_matching_mode() {
        let click = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(report(MouseReport::Drag(MouseButton::Left), 0, 0, click), None);
        let drag = TermMode::MOUSE_DRAG | TermMode::SGR_MOUSE;
        assert_eq!(report(MouseReport::Drag(MouseButton::Left), 0, 0, drag).unwrap(), b"\x1b[<32;1;1M");
        assert_eq!(report(MouseReport::Motion, 0, 0, drag), None);
        let motion = TermMode::MOUSE_MOTION | TermMode::SGR_MOUSE;
        assert_eq!(report(MouseReport::Motion, 3, 1, motion).unwrap(), b"\x1b[<35;4;2M");
    }
}
