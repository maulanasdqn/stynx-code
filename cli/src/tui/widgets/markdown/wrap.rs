use ratatui::{
    style::Style,
    text::{Line, Span},
};

pub(super) fn wrap_spans(spans: &[Span<'static>], width: usize) -> Vec<Vec<Span<'static>>> {
    let width = width.max(1);
    let mut words: Vec<(String, Style, bool)> = Vec::new();
    let mut after_space = true;
    for s in spans {
        for (i, w) in s.content.split(' ').enumerate() {
            if i > 0 {
                after_space = true;
            }
            if !w.is_empty() {
                words.push((w.to_string(), s.style, !after_space));
                after_space = false;
            }
        }
    }

    let mut lines: Vec<Vec<Span<'static>>> = Vec::new();
    let mut current_line: Vec<Span<'static>> = Vec::new();
    let mut current_width = 0usize;

    for (word, style, glued) in words {
        let wlen = word.chars().count();
        if wlen > width {
            if current_width > 0 {
                lines.push(std::mem::take(&mut current_line));
                current_width = 0;
            }
            let chars: Vec<char> = word.chars().collect();
            let mut char_index = 0;
            while char_index < chars.len() {
                let take = (width - current_width).min(chars.len() - char_index).max(1);
                let chunk: String = chars[char_index..char_index + take].iter().collect();
                current_line.push(Span::styled(chunk, style));
                current_width += take;
                char_index += take;
                if char_index < chars.len() {
                    lines.push(std::mem::take(&mut current_line));
                    current_width = 0;
                }
            }
            continue;
        }
        let need = if current_width == 0 || glued { wlen } else { wlen + 1 };
        if current_width > 0 && current_width + need > width {
            lines.push(std::mem::take(&mut current_line));
            current_width = 0;
        }
        if current_width > 0 && !glued {
            current_line.push(Span::styled(" ".to_string(), Style::default()));
            current_width += 1;
        }
        current_line.push(Span::styled(word, style));
        current_width += wlen;
    }
    lines.push(current_line);
    lines
}

pub(super) fn build_wrapped_lines(
    prefix: &str,
    prefix_style: Style,
    body_lines: Vec<Vec<Span<'static>>>,
    hang: usize,
) -> Vec<Line<'static>> {
    let mut out: Vec<Line<'static>> = Vec::new();
    for (k, segs) in body_lines.into_iter().enumerate() {
        let mut spans: Vec<Span<'static>> = Vec::new();
        if k == 0 {
            spans.push(Span::styled(prefix.to_string(), prefix_style));
        } else {
            spans.push(Span::styled(" ".repeat(hang), Style::default()));
        }
        spans.extend(segs);
        out.push(Line::from(spans));
    }
    if out.is_empty() {
        out.push(Line::from(Span::styled(prefix.to_string(), prefix_style)));
    }
    out
}
