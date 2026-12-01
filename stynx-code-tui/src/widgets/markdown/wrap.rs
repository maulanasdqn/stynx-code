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
    let mut cur: Vec<Span<'static>> = Vec::new();
    let mut cur_w = 0usize;

    for (word, style, glued) in words {
        let wlen = word.chars().count();
        if wlen > width {
            if cur_w > 0 {
                lines.push(std::mem::take(&mut cur));
                cur_w = 0;
            }
            let chars: Vec<char> = word.chars().collect();
            let mut idx = 0;
            while idx < chars.len() {
                let take = (width - cur_w).min(chars.len() - idx).max(1);
                let chunk: String = chars[idx..idx + take].iter().collect();
                cur.push(Span::styled(chunk, style));
                cur_w += take;
                idx += take;
                if idx < chars.len() {
                    lines.push(std::mem::take(&mut cur));
                    cur_w = 0;
                }
            }
            continue;
        }
        let need = if cur_w == 0 || glued { wlen } else { wlen + 1 };
        if cur_w > 0 && cur_w + need > width {
            lines.push(std::mem::take(&mut cur));
            cur_w = 0;
        }
        if cur_w > 0 && !glued {
            cur.push(Span::styled(" ".to_string(), Style::default()));
            cur_w += 1;
        }
        cur.push(Span::styled(word, style));
        cur_w += wlen;
    }
    lines.push(cur);
    lines
}

pub(super) fn assemble_wrapped(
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
