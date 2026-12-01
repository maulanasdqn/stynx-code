use ratatui::{
    style::Style,
    text::{Line, Span},
};

type SpanWord = (String, Style, bool);

struct SpanLines {
    width: usize,
    lines: Vec<Vec<Span<'static>>>,
    current_line: Vec<Span<'static>>,
    current_width: usize,
}

impl SpanLines {
    fn push_current_line(&mut self) {
        self.lines.push(std::mem::take(&mut self.current_line));
        self.current_width = 0;
    }

    fn push_long_word(&mut self, word: &str, style: Style) {
        if self.current_width > 0 {
            self.push_current_line();
        }
        let chars: Vec<char> = word.chars().collect();
        let mut char_index = 0;
        while char_index < chars.len() {
            let take = (self.width - self.current_width).min(chars.len() - char_index).max(1);
            let chunk: String = chars[char_index..char_index + take].iter().collect();
            self.current_line.push(Span::styled(chunk, style));
            self.current_width += take;
            char_index += take;
            if char_index < chars.len() {
                self.push_current_line();
            }
        }
    }

    fn push_word(&mut self, (word, style, glued): SpanWord) {
        let wlen = word.chars().count();
        if wlen > self.width {
            self.push_long_word(&word, style);
            return;
        }
        let need = if self.current_width == 0 || glued { wlen } else { wlen + 1 };
        if self.current_width > 0 && self.current_width + need > self.width {
            self.push_current_line();
        }
        if self.current_width > 0 && !glued {
            self.current_line.push(Span::styled(" ".to_string(), Style::default()));
            self.current_width += 1;
        }
        self.current_line.push(Span::styled(word, style));
        self.current_width += wlen;
    }

    fn into_lines(mut self) -> Vec<Vec<Span<'static>>> {
        self.lines.push(self.current_line);
        self.lines
    }
}

fn split_span_words(spans: &[Span<'static>]) -> Vec<SpanWord> {
    let mut words: Vec<SpanWord> = Vec::new();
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
    words
}

pub(super) fn wrap_spans(spans: &[Span<'static>], width: usize) -> Vec<Vec<Span<'static>>> {
    let mut layout = SpanLines {
        width: width.max(1),
        lines: Vec::new(),
        current_line: Vec::new(),
        current_width: 0,
    };
    for word in split_span_words(spans) {
        layout.push_word(word);
    }
    layout.into_lines()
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
