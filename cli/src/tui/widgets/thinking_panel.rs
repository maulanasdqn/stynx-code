use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};

use crate::tui::theme;
use crate::tui::widgets::spinner::FRAMES;

mod line_wrap;

use line_wrap::{split_inline_words, split_line_prefix, wrap_indented_words, WrapIndent};

pub struct ThinkingPanel<'a> {
    pub text: &'a str,
    pub spinner_frame: usize,
}

impl<'a> ThinkingPanel<'a> {
    pub fn new(text: &'a str, spinner_frame: usize) -> Self {
        Self { text, spinner_frame }
    }
}

fn list_body_lines(text: &str, visible_body: usize) -> Vec<&str> {
    let mut v: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect();
    if v.len() > visible_body {
        v = v[v.len() - visible_body..].to_vec();
    }
    v
}

fn paint_panel_background(area: Rect, buf: &mut Buffer, accent: Color) {
    let panel = theme::get_background_panel();
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            buf[(x, y)].set_style(Style::default().bg(panel));
        }
    }

    for y in area.y..area.y + area.height {
        buf[(area.x, y)]
            .set_char('▌')
            .set_style(Style::default().fg(accent).bg(panel));
    }
}

fn build_header_line(frame: char, accent: Color) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("{frame} "),
            Style::default()
                .fg(accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " Thinking",
            Style::default()
                .fg(theme::get_text_muted())
                .add_modifier(Modifier::BOLD),
        ),
    ])
}

impl<'a> Widget for ThinkingPanel<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if self.text.trim().is_empty() || area.height == 0 || area.width < 4 {
            return;
        }

        let frame = FRAMES[self.spinner_frame % FRAMES.len()];

        let visible_body = (area.height as usize).saturating_sub(1);
        let body_lines = list_body_lines(self.text, visible_body);

        let accent = theme::get_iris();
        let area = Rect { x: area.x + 1, width: area.width.saturating_sub(3), ..area };

        paint_panel_background(area, buf, accent);

        let pad: u16 = 2;
        let inner_x = area.x + pad;
        let inner_width = area.width.saturating_sub(pad + 1) as usize;

        let header = build_header_line(frame, accent);

        let inner_area = Rect {
            x: inner_x,
            y: area.y,
            width: inner_width as u16,
            height: area.height,
        };

        let mut lines: Vec<Line<'static>> = vec![header];
        for raw in body_lines {
            lines.extend(wrap_thinking_line(raw.trim_end(), inner_width));
        }

        Paragraph::new(lines).render(inner_area, buf);
    }
}

fn wrap_thinking_line(raw: &str, width: usize) -> Vec<Line<'static>> {
    let width = width.max(1);
    let trimmed = raw.trim_start();
    let indent_w = raw.len() - trimmed.len();
    let base_indent = indent_w;

    let (prefix, body, prefix_style) = split_line_prefix(trimmed);

    let hang = base_indent + prefix.chars().count();
    let avail = width.saturating_sub(hang).max(1);

    let words = split_inline_words(body);

    let indent = WrapIndent { base_indent, hang, prefix, prefix_style };
    wrap_indented_words(words, &indent, avail)
}

fn split_numbered(s: &str) -> Option<(String, &str)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() { i += 1; }
    if i == 0 || i >= bytes.len() { return None; }
    if bytes[i] == b'.' && i + 1 < bytes.len() && bytes[i + 1] == b' ' {
        let number = s[..i].to_string();
        let rest = &s[i + 2..];
        Some((number, rest))
    } else {
        None
    }
}

fn extract_bold_text(chars: &[char], start: usize) -> (String, usize) {
    let mut i = start;
    let mut inner = String::new();
    while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '*') {
        inner.push(chars[i]);
        i += 1;
    }
    (inner, i)
}

fn extract_code_text(chars: &[char], start: usize) -> (String, usize) {
    let mut i = start;
    let mut inner = String::new();
    while i < chars.len() && chars[i] != '`' {
        inner.push(chars[i]);
        i += 1;
    }
    (inner, i)
}

fn parse_thinking_inline(text: &str) -> Vec<Span<'static>> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let base = Style::default().fg(theme::get_muted()).add_modifier(Modifier::ITALIC);
    let bold = Style::default().fg(theme::get_subtle()).add_modifier(Modifier::BOLD);
    let code = Style::default().fg(theme::get_foam()).add_modifier(Modifier::ITALIC);

    let flush = |buf: &mut String, spans: &mut Vec<Span<'static>>| {
        if !buf.is_empty() {
            spans.push(Span::styled(std::mem::take(buf), base));
        }
    };

    while i < chars.len() {
        if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '*' {
            flush(&mut buf, &mut spans);
            let (inner, end) = extract_bold_text(&chars, i + 2);
            spans.push(Span::styled(inner, bold));
            i = end + 2;
        } else if chars[i] == '`' {
            flush(&mut buf, &mut spans);
            let (inner, end) = extract_code_text(&chars, i + 1);
            spans.push(Span::styled(inner, code));
            i = end;
            if i < chars.len() { i += 1; }
        } else {
            buf.push(chars[i]);
            i += 1;
        }
    }
    flush(&mut buf, &mut spans);
    spans
}
