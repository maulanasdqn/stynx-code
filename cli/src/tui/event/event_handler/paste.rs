use crate::tui::state::AppState;

pub(super) fn paste_clipboard(state: &mut AppState) {
    use crate::tui::clipboard::{PasteOutcome, read_clipboard};
    match read_clipboard() {
        PasteOutcome::Image { path } => {
            let image_number = state.input.insert_image_paste(path);
            state.input.insert_char(' ');
            state.toasts.show_success(format!("attached image #{image_number}"));
        }
        PasteOutcome::Text(text) => {
            if text.len() > 200 || text.matches('\n').count() > 4 {
                let lines = text.lines().count().max(1);
                let chars = text.chars().count();
                let token = format!("[Pasted {lines} lines, {chars} chars]");
                for c in token.chars() { state.input.insert_char(c); }
                state.input.pasted_buffer = Some(text);
            } else {
                for c in text.chars() { state.input.insert_char(c); }
            }
        }
        PasteOutcome::Empty => {
            state.toasts.show_warning("clipboard empty");
        }
    }
}

pub(super) fn sanitize_paste(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            if next == b'[' || next == b']' || next == b'O' || next == b'P' {
                i += 2;
                while i < bytes.len() {
                    let b = bytes[i];
                    let terminator = match next {
                        b'[' | b'O' => b.is_ascii_alphabetic() || b == b'~',
                        b']' => b == 0x07 || b == 0x1b,
                        b'P' => b == 0x1b,
                        _ => false,
                    };
                    i += 1;
                    if terminator {
                        if next == b']' && i < bytes.len() && bytes[i - 1] == 0x1b && bytes[i] == b'\\' {
                            i += 1;
                        }
                        break;
                    }
                }
                continue;
            }
            if next == 0x1b {
                i += 1;
                continue;
            }
        }
        let c = bytes[i];
        if c == b'\n' || c == b'\t' || c == b'\r' || c >= 0x20 {
            if c >= 0x80 {
                let mut j = i + 1;
                while j < bytes.len() && bytes[j] >= 0x80 && bytes[j] < 0xC0 { j += 1; }
                if let Ok(s) = std::str::from_utf8(&bytes[i..j]) {
                    out.push_str(s);
                }
                i = j;
                continue;
            }
            out.push(c as char);
        }
        i += 1;
    }
    out
}
