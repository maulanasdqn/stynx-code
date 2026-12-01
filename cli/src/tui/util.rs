
pub fn strip_ansi(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0x1b && i + 1 < bytes.len() {
            i = compute_escape_end(bytes, i);
            continue;
        }

        if b < 0x20 && b != b'\n' && b != b'\t' && b != b'\r' {
            i += 1;
            continue;
        }

        let char_end = compute_char_end(bytes, i);
        out.push_str(&input[i..char_end]);
        i = char_end;
    }
    out
}

fn compute_escape_end(bytes: &[u8], start: usize) -> usize {
    let next = bytes[start + 1];

    if next == b'[' {
        return compute_control_sequence_end(bytes, start + 2);
    }

    if next == b']' {
        return compute_system_command_end(bytes, start + 2);
    }

    if matches!(next, b'(' | b')' | b'*' | b'+' | b'#') && start + 2 < bytes.len() {
        return start + 3;
    }

    start + 1
}

fn compute_control_sequence_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while end < bytes.len() {
        let byte = bytes[end];
        if (0x40..=0x7e).contains(&byte) {
            end += 1;
            break;
        }
        end += 1;
    }
    end
}

fn compute_system_command_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while end < bytes.len() {
        let byte = bytes[end];
        if byte == 0x07 {
            end += 1;
            break;
        }
        if byte == 0x1b && end + 1 < bytes.len() && bytes[end + 1] == b'\\' {
            end += 2;
            break;
        }
        end += 1;
    }
    end
}

fn compute_char_end(bytes: &[u8], i: usize) -> usize {
    let b = bytes[i];
    let width = if b < 0x80 {
        1
    } else if b & 0xe0 == 0xc0 {
        2
    } else if b & 0xf0 == 0xe0 {
        3
    } else if b & 0xf8 == 0xf0 {
        4
    } else {
        1
    };
    (i + width).min(bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strips_csi() {
        assert_eq!(strip_ansi("\x1b[31mred\x1b[0m"), "red");
        assert_eq!(strip_ansi("\x1b[1;33mwarn\x1b[m hi"), "warn hi");
    }

    #[test]
    fn test_strips_osc() {
        assert_eq!(strip_ansi("\x1b]0;title\x07after"), "after");
        assert_eq!(strip_ansi("\x1b]0;title\x1b\\after"), "after");
    }

    #[test]
    fn test_keeps_unicode() {
        assert_eq!(strip_ansi("héllo 🦀"), "héllo 🦀");
    }
}
