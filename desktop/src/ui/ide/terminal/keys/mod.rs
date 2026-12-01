use alacritty_terminal::term::TermMode;
use gpui_kit::Keystroke;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardShortcut {
    Copy,
    Paste,
}

pub fn match_clipboard_shortcut(keystroke: &Keystroke) -> Option<ClipboardShortcut> {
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

pub fn encode_key(keystroke: &Keystroke, mode: TermMode, capslock: bool) -> Option<Vec<u8>> {
    let m = &keystroke.modifiers;
    if m.platform {
        return None;
    }
    let app_cursor = mode.contains(TermMode::APP_CURSOR);
    let param = 1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.control as u8;
    let meta = |bytes: &[u8]| -> Vec<u8> { if m.alt { [b"\x1b".as_slice(), bytes].concat() } else { bytes.to_vec() } };
    let key = keystroke.key.as_str();
    if let Some(bytes) = encode_special_key(key, param, app_cursor) {
        return Some(bytes);
    }
    let bytes = match key {
        "enter" => meta(b"\r"),
        "backspace" => meta(if m.control { b"\x08" } else { b"\x7f" }),
        "tab" if m.shift => b"\x1b[Z".to_vec(),
        "tab" => meta(b"\t"),
        "escape" => meta(b"\x1b"),
        "space" if m.control => meta(b"\0"),
        "space" => meta(b" "),
        key if m.control => meta(&[encode_control_key(key)?]),
        key if m.alt && key.chars().count() == 1 => meta(apply_shift(key, m.shift).as_bytes()),
        _ => {
            let text = keystroke.key_char.as_ref()?;
            let text =
                if capslock && text.chars().all(char::is_alphabetic) { text.to_uppercase() } else { text.clone() };
            text.into_bytes()
        }
    };
    Some(bytes)
}

fn encode_special_key(key: &str, param: u8, app_cursor: bool) -> Option<Vec<u8>> {
    let bytes = match key {
        "up" => encode_cursor_key(b'A', param, app_cursor),
        "down" => encode_cursor_key(b'B', param, app_cursor),
        "right" if cfg!(target_os = "macos") && param == 3 => b"\x1bf".to_vec(),
        "right" => encode_cursor_key(b'C', param, app_cursor),
        "left" if cfg!(target_os = "macos") && param == 3 => b"\x1bb".to_vec(),
        "left" => encode_cursor_key(b'D', param, app_cursor),
        "home" => encode_cursor_key(b'H', param, app_cursor),
        "end" => encode_cursor_key(b'F', param, app_cursor),
        "insert" => encode_tilde_key(2, param),
        "delete" => encode_tilde_key(3, param),
        "pageup" => encode_tilde_key(5, param),
        "pagedown" => encode_tilde_key(6, param),
        "f1" => encode_function_key(b'P', param),
        "f2" => encode_function_key(b'Q', param),
        "f3" => encode_function_key(b'R', param),
        "f4" => encode_function_key(b'S', param),
        "f5" => encode_tilde_key(15, param),
        "f6" => encode_tilde_key(17, param),
        "f7" => encode_tilde_key(18, param),
        "f8" => encode_tilde_key(19, param),
        "f9" => encode_tilde_key(20, param),
        "f10" => encode_tilde_key(21, param),
        "f11" => encode_tilde_key(23, param),
        "f12" => encode_tilde_key(24, param),
        _ => return None,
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

fn encode_cursor_key(code: u8, param: u8, app_cursor: bool) -> Vec<u8> {
    if param > 1 {
        format!("\x1b[1;{param}{}", code as char).into_bytes()
    } else if app_cursor {
        vec![0x1b, b'O', code]
    } else {
        vec![0x1b, b'[', code]
    }
}

fn encode_function_key(code: u8, param: u8) -> Vec<u8> {
    if param > 1 { format!("\x1b[1;{param}{}", code as char).into_bytes() } else { vec![0x1b, b'O', code] }
}

fn encode_tilde_key(number: u8, param: u8) -> Vec<u8> {
    if param > 1 { format!("\x1b[{number};{param}~").into_bytes() } else { format!("\x1b[{number}~").into_bytes() }
}

fn encode_control_key(key: &str) -> Option<u8> {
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

fn apply_shift(key: &str, shift: bool) -> String {
    if shift { key.to_uppercase() } else { key.to_string() }
}

#[cfg(test)]
mod tests;
