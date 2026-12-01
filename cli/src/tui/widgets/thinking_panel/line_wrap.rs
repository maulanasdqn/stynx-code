use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::tui::theme;
use super::{parse_thinking_inline, split_numbered};

pub(super) struct WrapIndent {
    pub(super) base_indent: usize,
    pub(super) hang: usize,
    pub(super) prefix: String,
    pub(super) prefix_style: Style,
}

impl WrapIndent {
    fn build_first_spans(&self) -> Vec<Span<'static>> {
        let mut spans = vec![Span::styled(" ".repeat(self.base_indent), Style::default())];
        if !self.prefix.is_empty() {
            spans.push(Span::styled(self.prefix.clone(), self.prefix_style));
        }
        spans
    }

    fn build_hang_spans(&self) -> Vec<Span<'static>> {
        vec![Span::styled(" ".repeat(self.hang), Style::default())]
    }
}

pub(super) fn split_line_prefix(trimmed: &str) -> (String, &str, Style) {
    if let Some(rest) = trimmed.strip_prefix("### ") {
        ("### ".to_string(), rest, Style::default().fg(theme::get_subtle()).add_modifier(Modifier::BOLD))
    } else if let Some(rest) = trimmed.strip_prefix("## ") {
        ("## ".to_string(), rest, Style::default().fg(theme::get_subtle()).add_modifier(Modifier::BOLD))
    } else if let Some(rest) = trimmed.strip_prefix("# ") {
        ("# ".to_string(), rest, Style::default().fg(theme::get_subtle()).add_modifier(Modifier::BOLD))
    } else if let Some(rest) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
        ("• ".to_string(), rest, Style::default().fg(theme::get_subtle()))
    } else if let Some((num, rest)) = split_numbered(trimmed) {
        (format!("{num}. "), rest, Style::default().fg(theme::get_subtle()))
    } else {
        (String::new(), trimmed, Style::default())
    }
}

pub(super) fn split_inline_words(body: &str) -> Vec<(String, Style)> {
    let mut words: Vec<(String, Style)> = Vec::new();
    for span in parse_thinking_inline(body) {
        let style = span.style;
        for w in span.content.split(' ') {
            if !w.is_empty() {
                words.push((w.to_string(), style));
            }
        }
    }
    words
}

pub(super) fn wrap_indented_words(words: Vec<(String, Style)>, indent: &WrapIndent, avail: usize) -> Vec<Line<'static>> {
    let mut out: Vec<Line<'static>> = Vec::new();
    let mut spans = indent.build_first_spans();
    let mut line_columns = 0usize;

    for (word, style) in words {
        let wlen = word.chars().count();
        let need = if line_columns == 0 { wlen } else { wlen + 1 };
        if line_columns > 0 && line_columns + need > avail {
            out.push(Line::from(std::mem::take(&mut spans)));
            spans = indent.build_hang_spans();
            line_columns = 0;
        }
        if line_columns > 0 {
            spans.push(Span::styled(" ".to_string(), Style::default()));
            line_columns += 1;
        }
        spans.push(Span::styled(word, style));
        line_columns += wlen;
    }
    out.push(Line::from(spans));
    out
}
