//! Keystroke to PTY byte translation, following xterm.js with
//! `macOptionIsMeta` so the web build's muscle memory carries over.

use alacritty_terminal::term::TermMode;
use gpui_kit::Keystroke;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardShortcut {
    Copy,
    Paste,
}

/// ⌘C / ⌘V on macOS, Ctrl+Shift+C / Ctrl+Shift+V elsewhere, since plain
/// Ctrl+C belongs to the shell.
pub fn clipboard_shortcut(keystroke: &Keystroke) -> Option<ClipboardShortcut> {
    let m = &keystroke.modifiers;
    let chord = if cfg!(target_os = "macos") {
        m.platform && !m.control && !m.alt && !m.shift
    } else {
        m.control && m.shift && !m.alt && !m.platform
    };
    match keystroke.key.as_str() {
        "c" if chord => Some(ClipboardShortcut::Copy),
        "v" if chord => Some(ClipboardShortcut::Paste),
        _ => None,
    }
}

/// The bytes a keystroke sends to the shell, or `None` when the terminal
/// does not handle it and it should keep propagating (⌘ shortcuts). Caps
/// Lock is applied here because typed characters arrive without it.
pub fn key_bytes(keystroke: &Keystroke, mode: TermMode, capslock: bool) -> Option<Vec<u8>> {
    let m = &keystroke.modifiers;
    if m.platform {
        return None;
    }
    let app_cursor = mode.contains(TermMode::APP_CURSOR);
    let param = 1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.control as u8;
    let meta = |bytes: &[u8]| -> Vec<u8> { if m.alt { [b"\x1b".as_slice(), bytes].concat() } else { bytes.to_vec() } };
    let bytes = match keystroke.key.as_str() {
        "enter" => meta(b"\r"),
        "backspace" => meta(if m.control { b"\x08" } else { b"\x7f" }),
        "tab" if m.shift => b"\x1b[Z".to_vec(),
        "tab" => meta(b"\t"),
        "escape" => meta(b"\x1b"),
        "space" if m.control => meta(b"\0"),
        "space" => meta(b" "),
        "up" => cursor_key(b'A', param, app_cursor),
        "down" => cursor_key(b'B', param, app_cursor),
        "right" if cfg!(target_os = "macos") && param == 3 => b"\x1bf".to_vec(),
        "right" => cursor_key(b'C', param, app_cursor),
        "left" if cfg!(target_os = "macos") && param == 3 => b"\x1bb".to_vec(),
        "left" => cursor_key(b'D', param, app_cursor),
        "home" => cursor_key(b'H', param, app_cursor),
        "end" => cursor_key(b'F', param, app_cursor),
        "insert" => tilde_key(2, param),
        "delete" => tilde_key(3, param),
        "pageup" => tilde_key(5, param),
        "pagedown" => tilde_key(6, param),
        "f1" => function_key(b'P', param),
        "f2" => function_key(b'Q', param),
        "f3" => function_key(b'R', param),
        "f4" => function_key(b'S', param),
        "f5" => tilde_key(15, param),
        "f6" => tilde_key(17, param),
        "f7" => tilde_key(18, param),
        "f8" => tilde_key(19, param),
        "f9" => tilde_key(20, param),
        "f10" => tilde_key(21, param),
        "f11" => tilde_key(23, param),
        "f12" => tilde_key(24, param),
        key if m.control => meta(&[control_byte(key)?]),
        key if m.alt && key.chars().count() == 1 => meta(shifted(key, m.shift).as_bytes()),
        _ => {
            let text = keystroke.key_char.as_ref()?;
            let text =
                if capslock && text.chars().all(char::is_alphabetic) { text.to_uppercase() } else { text.clone() };
            text.into_bytes()
        }
    };
    Some(bytes)
}

/// Clipboard text as the shell expects it: CR line endings, wrapped in
/// bracketed-paste markers when the application asked for them. Escape bytes
/// are dropped from bracketed pastes so the text cannot end the bracket.
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if !bracketed {
        return text.into_bytes();
    }
    let mut bytes = b"\x1b[200~".to_vec();
    bytes.extend(text.bytes().filter(|&byte| byte != 0x1b));
    bytes.extend_from_slice(b"\x1b[201~");
    bytes
}

/// The arrow up/down sequence a wheel notch sends to full-screen programs
/// that do not track the mouse.
pub fn scroll_arrow(up: bool, mode: TermMode) -> &'static [u8] {
    match (up, mode.contains(TermMode::APP_CURSOR)) {
        (true, true) => b"\x1bOA",
        (true, false) => b"\x1b[A",
        (false, true) => b"\x1bOB",
        (false, false) => b"\x1b[B",
    }
}

fn cursor_key(code: u8, param: u8, app_cursor: bool) -> Vec<u8> {
    if param > 1 {
        format!("\x1b[1;{param}{}", code as char).into_bytes()
    } else if app_cursor {
        vec![0x1b, b'O', code]
    } else {
        vec![0x1b, b'[', code]
    }
}

fn function_key(code: u8, param: u8) -> Vec<u8> {
    if param > 1 { format!("\x1b[1;{param}{}", code as char).into_bytes() } else { vec![0x1b, b'O', code] }
}

fn tilde_key(number: u8, param: u8) -> Vec<u8> {
    if param > 1 { format!("\x1b[{number};{param}~").into_bytes() } else { format!("\x1b[{number}~").into_bytes() }
}

fn control_byte(key: &str) -> Option<u8> {
    let [byte] = key.as_bytes() else { return None };
    match byte {
        b'a'..=b'z' => Some(byte - b'a' + 1),
        b'@' | b'2' => Some(0),
        b'[' | b'3' => Some(0x1b),
        b'\\' | b'4' => Some(0x1c),
        b']' | b'5' => Some(0x1d),
        b'^' | b'6' => Some(0x1e),
        b'_' | b'-' | b'/' | b'7' => Some(0x1f),
        b'?' | b'8' => Some(0x7f),
        _ => None,
    }
}

fn shifted(key: &str, shift: bool) -> String {
    if shift { key.to_uppercase() } else { key.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::Modifiers;

    fn stroke(modifiers: &str, key: &str, key_char: Option<&str>) -> Keystroke {
        let modifiers = Modifiers {
            control: modifiers.contains("ctrl"),
            alt: modifiers.contains("alt"),
            shift: modifiers.contains("shift"),
            platform: modifiers.contains("cmd"),
            function: false,
        };
        Keystroke { modifiers, key: key.into(), key_char: key_char.map(Into::into) }
    }

    fn bytes(modifiers: &str, key: &str, key_char: Option<&str>) -> Option<Vec<u8>> {
        key_bytes(&stroke(modifiers, key, key_char), TermMode::default(), false)
    }

    #[test]
    fn printable_text_uses_the_typed_character() {
        assert_eq!(bytes("", "a", Some("a")).unwrap(), b"a");
        assert_eq!(bytes("shift", "a", Some("A")).unwrap(), b"A");
        assert_eq!(bytes("", "e", Some("é")).unwrap(), "é".as_bytes());
        assert_eq!(bytes("", "space", Some(" ")).unwrap(), b" ");
        assert_eq!(bytes("", "", None), None);
    }

    #[test]
    fn caps_lock_uppercases_letters_only() {
        let caps = |key: &str, key_char: &str| key_bytes(&stroke("", key, Some(key_char)), TermMode::default(), true);
        assert_eq!(caps("a", "a").unwrap(), b"A");
        assert_eq!(caps("1", "1").unwrap(), b"1");
        assert_eq!(key_bytes(&stroke("ctrl", "a", None), TermMode::default(), true).unwrap(), b"\x01");
    }

    #[test]
    fn editing_keys() {
        assert_eq!(bytes("", "enter", Some("\n")).unwrap(), b"\r");
        assert_eq!(bytes("shift", "enter", Some("\n")).unwrap(), b"\r");
        assert_eq!(bytes("alt", "enter", None).unwrap(), b"\x1b\r");
        assert_eq!(bytes("", "backspace", None).unwrap(), b"\x7f");
        assert_eq!(bytes("ctrl", "backspace", None).unwrap(), b"\x08");
        assert_eq!(bytes("alt", "backspace", None).unwrap(), b"\x1b\x7f");
        assert_eq!(bytes("", "tab", Some("\t")).unwrap(), b"\t");
        assert_eq!(bytes("shift", "tab", None).unwrap(), b"\x1b[Z");
        assert_eq!(bytes("", "escape", None).unwrap(), b"\x1b");
        assert_eq!(bytes("", "delete", None).unwrap(), b"\x1b[3~");
        assert_eq!(bytes("shift", "delete", None).unwrap(), b"\x1b[3;2~");
        assert_eq!(bytes("", "insert", None).unwrap(), b"\x1b[2~");
        assert_eq!(bytes("", "pageup", None).unwrap(), b"\x1b[5~");
        assert_eq!(bytes("ctrl", "pagedown", None).unwrap(), b"\x1b[6;5~");
    }

    #[test]
    fn cursor_keys_follow_application_mode() {
        assert_eq!(bytes("", "up", None).unwrap(), b"\x1b[A");
        assert_eq!(bytes("", "home", None).unwrap(), b"\x1b[H");
        assert_eq!(bytes("shift", "up", None).unwrap(), b"\x1b[1;2A");
        assert_eq!(bytes("ctrl", "left", None).unwrap(), b"\x1b[1;5D");
        assert_eq!(bytes("ctrl-shift", "end", None).unwrap(), b"\x1b[1;6F");
        let app = TermMode::APP_CURSOR;
        assert_eq!(key_bytes(&stroke("", "down", None), app, false).unwrap(), b"\x1bOB");
        assert_eq!(key_bytes(&stroke("", "end", None), app, false).unwrap(), b"\x1bOF");
        assert_eq!(key_bytes(&stroke("shift", "down", None), app, false).unwrap(), b"\x1b[1;2B");
    }

    #[test]
    fn option_arrows_move_by_word() {
        if cfg!(target_os = "macos") {
            assert_eq!(bytes("alt", "left", None).unwrap(), b"\x1bb");
            assert_eq!(bytes("alt", "right", None).unwrap(), b"\x1bf");
        } else {
            assert_eq!(bytes("alt", "left", None).unwrap(), b"\x1b[1;3D");
        }
        assert_eq!(bytes("alt", "up", None).unwrap(), b"\x1b[1;3A");
    }

    #[test]
    fn function_keys() {
        assert_eq!(bytes("", "f1", None).unwrap(), b"\x1bOP");
        assert_eq!(bytes("shift", "f4", None).unwrap(), b"\x1b[1;2S");
        assert_eq!(bytes("", "f5", None).unwrap(), b"\x1b[15~");
        assert_eq!(bytes("ctrl", "f10", None).unwrap(), b"\x1b[21;5~");
        assert_eq!(bytes("", "f12", None).unwrap(), b"\x1b[24~");
    }

    #[test]
    fn control_combinations() {
        assert_eq!(bytes("ctrl", "c", None).unwrap(), b"\x03");
        assert_eq!(bytes("ctrl-shift", "a", None).unwrap(), b"\x01");
        assert_eq!(bytes("ctrl", "[", None).unwrap(), b"\x1b");
        assert_eq!(bytes("ctrl", "space", None).unwrap(), b"\0");
        assert_eq!(bytes("ctrl", "/", None).unwrap(), b"\x1f");
        assert_eq!(bytes("ctrl-alt", "x", None).unwrap(), b"\x1b\x18");
        assert_eq!(bytes("ctrl", "1", None), None);
    }

    #[test]
    fn option_is_meta() {
        assert_eq!(bytes("alt", "f", Some("ƒ")).unwrap(), b"\x1bf");
        assert_eq!(bytes("alt-shift", "f", Some("Ï")).unwrap(), b"\x1bF");
        assert_eq!(bytes("alt", ".", Some("≥")).unwrap(), b"\x1b.");
        assert_eq!(bytes("alt", "space", Some(" ")).unwrap(), b"\x1b ");
    }

    #[test]
    fn command_shortcuts_propagate() {
        assert_eq!(bytes("cmd", "k", None), None);
        assert_eq!(bytes("cmd", "left", None), None);
    }

    #[test]
    fn clipboard_shortcuts() {
        let (copy, paste) = if cfg!(target_os = "macos") {
            (stroke("cmd", "c", None), stroke("cmd", "v", None))
        } else {
            (stroke("ctrl-shift", "c", None), stroke("ctrl-shift", "v", None))
        };
        assert_eq!(clipboard_shortcut(&copy), Some(ClipboardShortcut::Copy));
        assert_eq!(clipboard_shortcut(&paste), Some(ClipboardShortcut::Paste));
        assert_eq!(clipboard_shortcut(&stroke("ctrl", "c", None)), None);
        assert_eq!(clipboard_shortcut(&stroke("", "v", Some("v"))), None);
    }

    #[test]
    fn paste_normalizes_newlines_and_brackets() {
        assert_eq!(paste_bytes("a\nb\r\nc", false), b"a\rb\rc");
        assert_eq!(paste_bytes("ls\x1b[201~", true), b"\x1b[200~ls[201~\x1b[201~");
    }

    #[test]
    fn wheel_arrows_follow_application_mode() {
        assert_eq!(scroll_arrow(true, TermMode::default()), b"\x1b[A");
        assert_eq!(scroll_arrow(false, TermMode::APP_CURSOR), b"\x1bOB");
    }
}
