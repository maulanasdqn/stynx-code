use super::*;
use gpui_kit::Modifiers;

fn build_keystroke(modifiers: &str, key: &str, key_char: Option<&str>) -> Keystroke {
    let modifiers = Modifiers {
        control: modifiers.contains("ctrl"),
        alt: modifiers.contains("alt"),
        shift: modifiers.contains("shift"),
        platform: modifiers.contains("cmd"),
        function: false,
    };
    Keystroke { modifiers, key: key.into(), key_char: key_char.map(Into::into) }
}

fn encode_stroke(modifiers: &str, key: &str, key_char: Option<&str>) -> Option<Vec<u8>> {
    encode_key(&build_keystroke(modifiers, key, key_char), TermMode::default(), false)
}

#[test]
fn test_printable_text_uses_the_typed_character() {
    assert_eq!(encode_stroke("", "a", Some("a")).unwrap(), b"a");
    assert_eq!(encode_stroke("shift", "a", Some("A")).unwrap(), b"A");
    assert_eq!(encode_stroke("", "e", Some("é")).unwrap(), "é".as_bytes());
    assert_eq!(encode_stroke("", "space", Some(" ")).unwrap(), b" ");
    assert_eq!(encode_stroke("", "", None), None);
}

#[test]
fn test_caps_lock_uppercases_letters_only() {
    let caps = |key: &str, key_char: &str| encode_key(&build_keystroke("", key, Some(key_char)), TermMode::default(), true);
    assert_eq!(caps("a", "a").unwrap(), b"A");
    assert_eq!(caps("1", "1").unwrap(), b"1");
    assert_eq!(encode_key(&build_keystroke("ctrl", "a", None), TermMode::default(), true).unwrap(), b"\x01");
}

#[test]
fn test_editing_keys() {
    assert_eq!(encode_stroke("", "enter", Some("\n")).unwrap(), b"\r");
    assert_eq!(encode_stroke("shift", "enter", Some("\n")).unwrap(), b"\r");
    assert_eq!(encode_stroke("alt", "enter", None).unwrap(), b"\x1b\r");
    assert_eq!(encode_stroke("", "backspace", None).unwrap(), b"\x7f");
    assert_eq!(encode_stroke("ctrl", "backspace", None).unwrap(), b"\x08");
    assert_eq!(encode_stroke("alt", "backspace", None).unwrap(), b"\x1b\x7f");
    assert_eq!(encode_stroke("", "tab", Some("\t")).unwrap(), b"\t");
    assert_eq!(encode_stroke("shift", "tab", None).unwrap(), b"\x1b[Z");
    assert_eq!(encode_stroke("", "escape", None).unwrap(), b"\x1b");
    assert_eq!(encode_stroke("", "delete", None).unwrap(), b"\x1b[3~");
    assert_eq!(encode_stroke("shift", "delete", None).unwrap(), b"\x1b[3;2~");
    assert_eq!(encode_stroke("", "insert", None).unwrap(), b"\x1b[2~");
    assert_eq!(encode_stroke("", "pageup", None).unwrap(), b"\x1b[5~");
    assert_eq!(encode_stroke("ctrl", "pagedown", None).unwrap(), b"\x1b[6;5~");
}

#[test]
fn test_cursor_keys_follow_application_mode() {
    assert_eq!(encode_stroke("", "up", None).unwrap(), b"\x1b[A");
    assert_eq!(encode_stroke("", "home", None).unwrap(), b"\x1b[H");
    assert_eq!(encode_stroke("shift", "up", None).unwrap(), b"\x1b[1;2A");
    assert_eq!(encode_stroke("ctrl", "left", None).unwrap(), b"\x1b[1;5D");
    assert_eq!(encode_stroke("ctrl-shift", "end", None).unwrap(), b"\x1b[1;6F");
    let app = TermMode::APP_CURSOR;
    assert_eq!(encode_key(&build_keystroke("", "down", None), app, false).unwrap(), b"\x1bOB");
    assert_eq!(encode_key(&build_keystroke("", "end", None), app, false).unwrap(), b"\x1bOF");
    assert_eq!(encode_key(&build_keystroke("shift", "down", None), app, false).unwrap(), b"\x1b[1;2B");
}

#[test]
fn test_option_arrows_move_by_word() {
    if cfg!(target_os = "macos") {
        assert_eq!(encode_stroke("alt", "left", None).unwrap(), b"\x1bb");
        assert_eq!(encode_stroke("alt", "right", None).unwrap(), b"\x1bf");
    } else {
        assert_eq!(encode_stroke("alt", "left", None).unwrap(), b"\x1b[1;3D");
    }
    assert_eq!(encode_stroke("alt", "up", None).unwrap(), b"\x1b[1;3A");
}

#[test]
fn test_function_keys() {
    assert_eq!(encode_stroke("", "f1", None).unwrap(), b"\x1bOP");
    assert_eq!(encode_stroke("shift", "f4", None).unwrap(), b"\x1b[1;2S");
    assert_eq!(encode_stroke("", "f5", None).unwrap(), b"\x1b[15~");
    assert_eq!(encode_stroke("ctrl", "f10", None).unwrap(), b"\x1b[21;5~");
    assert_eq!(encode_stroke("", "f12", None).unwrap(), b"\x1b[24~");
}

#[test]
fn test_control_combinations() {
    assert_eq!(encode_stroke("ctrl", "c", None).unwrap(), b"\x03");
    assert_eq!(encode_stroke("ctrl-shift", "a", None).unwrap(), b"\x01");
    assert_eq!(encode_stroke("ctrl", "[", None).unwrap(), b"\x1b");
    assert_eq!(encode_stroke("ctrl", "space", None).unwrap(), b"\0");
    assert_eq!(encode_stroke("ctrl", "/", None).unwrap(), b"\x1f");
    assert_eq!(encode_stroke("ctrl-alt", "x", None).unwrap(), b"\x1b\x18");
    assert_eq!(encode_stroke("ctrl", "1", None), None);
}

#[test]
fn test_option_is_meta() {
    assert_eq!(encode_stroke("alt", "f", Some("ƒ")).unwrap(), b"\x1bf");
    assert_eq!(encode_stroke("alt-shift", "f", Some("Ï")).unwrap(), b"\x1bF");
    assert_eq!(encode_stroke("alt", ".", Some("≥")).unwrap(), b"\x1b.");
    assert_eq!(encode_stroke("alt", "space", Some(" ")).unwrap(), b"\x1b ");
}

#[test]
fn test_command_shortcuts_propagate() {
    assert_eq!(encode_stroke("cmd", "k", None), None);
    assert_eq!(encode_stroke("cmd", "left", None), None);
}

#[test]
fn test_clipboard_shortcuts() {
    let (copy, paste) = if cfg!(target_os = "macos") {
        (build_keystroke("cmd", "c", None), build_keystroke("cmd", "v", None))
    } else {
        (build_keystroke("ctrl-shift", "c", None), build_keystroke("ctrl-shift", "v", None))
    };
    assert_eq!(match_clipboard_shortcut(&copy), Some(ClipboardShortcut::Copy));
    assert_eq!(match_clipboard_shortcut(&paste), Some(ClipboardShortcut::Paste));
    assert_eq!(match_clipboard_shortcut(&build_keystroke("ctrl", "c", None)), None);
    assert_eq!(match_clipboard_shortcut(&build_keystroke("", "v", Some("v"))), None);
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
