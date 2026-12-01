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
        if let Some(end) = find_escape_end(bytes, i) {
            i = end;
            continue;
        }
        i = push_paste_byte(&mut out, bytes, i);
    }
    out
}

fn find_escape_end(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes[start] != 0x1b || start + 1 >= bytes.len() {
        return None;
    }
    let next = bytes[start + 1];
    if next == b'[' || next == b']' || next == b'O' || next == b'P' {
        return Some(compute_sequence_end(bytes, start + 2, next));
    }
    if next == 0x1b {
        return Some(start + 1);
    }
    None
}

fn compute_sequence_end(bytes: &[u8], start: usize, kind: u8) -> usize {
    let mut end = start;
    while end < bytes.len() {
        let is_terminator = is_sequence_terminator(kind, bytes[end]);
        end += 1;
        if !is_terminator {
            continue;
        }
        if kind == b']' && end < bytes.len() && bytes[end - 1] == 0x1b && bytes[end] == b'\\' {
            end += 1;
        }
        break;
    }
    end
}

fn is_sequence_terminator(kind: u8, byte: u8) -> bool {
    match kind {
        b'[' | b'O' => byte.is_ascii_alphabetic() || byte == b'~',
        b']' => byte == 0x07 || byte == 0x1b,
        b'P' => byte == 0x1b,
        _ => false,
    }
}

fn push_paste_byte(out: &mut String, bytes: &[u8], start: usize) -> usize {
    let byte = bytes[start];
    let is_kept = byte == b'\n' || byte == b'\t' || byte == b'\r' || byte >= 0x20;
    if !is_kept {
        return start + 1;
    }
    if byte >= 0x80 {
        return push_multibyte_char(out, bytes, start);
    }
    out.push(byte as char);
    start + 1
}

fn push_multibyte_char(out: &mut String, bytes: &[u8], start: usize) -> usize {
    let mut end = start + 1;
    while end < bytes.len() && bytes[end] >= 0x80 && bytes[end] < 0xC0 { end += 1; }
    if let Ok(text) = std::str::from_utf8(&bytes[start..end]) {
        out.push_str(text);
    }
    end
}
