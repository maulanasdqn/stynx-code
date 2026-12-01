use alacritty_terminal::term::TermMode;
use gpui_kit::Keystroke;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardShortcut {
    Copy,
    Paste,
}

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
mod tests;
