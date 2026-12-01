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
fn test_printable_text_uses_the_typed_character() {
    assert_eq!(bytes("", "a", Some("a")).unwrap(), b"a");
    assert_eq!(bytes("shift", "a", Some("A")).unwrap(), b"A");
    assert_eq!(bytes("", "e", Some("é")).unwrap(), "é".as_bytes());
    assert_eq!(bytes("", "space", Some(" ")).unwrap(), b" ");
    assert_eq!(bytes("", "", None), None);
}

#[test]
fn test_caps_lock_uppercases_letters_only() {
    let caps = |key: &str, key_char: &str| key_bytes(&stroke("", key, Some(key_char)), TermMode::default(), true);
    assert_eq!(caps("a", "a").unwrap(), b"A");
    assert_eq!(caps("1", "1").unwrap(), b"1");
    assert_eq!(key_bytes(&stroke("ctrl", "a", None), TermMode::default(), true).unwrap(), b"\x01");
}

#[test]
fn test_editing_keys() {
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
fn test_cursor_keys_follow_application_mode() {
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
fn test_option_arrows_move_by_word() {
    if cfg!(target_os = "macos") {
        assert_eq!(bytes("alt", "left", None).unwrap(), b"\x1bb");
        assert_eq!(bytes("alt", "right", None).unwrap(), b"\x1bf");
    } else {
        assert_eq!(bytes("alt", "left", None).unwrap(), b"\x1b[1;3D");
    }
    assert_eq!(bytes("alt", "up", None).unwrap(), b"\x1b[1;3A");
}

#[test]
fn test_function_keys() {
    assert_eq!(bytes("", "f1", None).unwrap(), b"\x1bOP");
    assert_eq!(bytes("shift", "f4", None).unwrap(), b"\x1b[1;2S");
    assert_eq!(bytes("", "f5", None).unwrap(), b"\x1b[15~");
    assert_eq!(bytes("ctrl", "f10", None).unwrap(), b"\x1b[21;5~");
    assert_eq!(bytes("", "f12", None).unwrap(), b"\x1b[24~");
}

#[test]
fn test_control_combinations() {
    assert_eq!(bytes("ctrl", "c", None).unwrap(), b"\x03");
    assert_eq!(bytes("ctrl-shift", "a", None).unwrap(), b"\x01");
    assert_eq!(bytes("ctrl", "[", None).unwrap(), b"\x1b");
    assert_eq!(bytes("ctrl", "space", None).unwrap(), b"\0");
    assert_eq!(bytes("ctrl", "/", None).unwrap(), b"\x1f");
    assert_eq!(bytes("ctrl-alt", "x", None).unwrap(), b"\x1b\x18");
    assert_eq!(bytes("ctrl", "1", None), None);
}

#[test]
fn test_option_is_meta() {
    assert_eq!(bytes("alt", "f", Some("ƒ")).unwrap(), b"\x1bf");
    assert_eq!(bytes("alt-shift", "f", Some("Ï")).unwrap(), b"\x1bF");
    assert_eq!(bytes("alt", ".", Some("≥")).unwrap(), b"\x1b.");
    assert_eq!(bytes("alt", "space", Some(" ")).unwrap(), b"\x1b ");
}

#[test]
fn test_command_shortcuts_propagate() {
    assert_eq!(bytes("cmd", "k", None), None);
    assert_eq!(bytes("cmd", "left", None), None);
}

#[test]
fn test_clipboard_shortcuts() {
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
fn test_paste_normalizes_newlines_and_brackets() {
    assert_eq!(paste_bytes("a\nb\r\nc", false), b"a\rb\rc");
    assert_eq!(paste_bytes("ls\x1b[201~", true), b"\x1b[200~ls[201~\x1b[201~");
}

#[test]
fn test_wheel_arrows_follow_application_mode() {
    assert_eq!(scroll_arrow(true, TermMode::default()), b"\x1b[A");
    assert_eq!(scroll_arrow(false, TermMode::APP_CURSOR), b"\x1bOB");
}
