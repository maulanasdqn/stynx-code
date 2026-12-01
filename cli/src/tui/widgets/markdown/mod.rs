use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::tui::theme;

mod table;
mod wrap;

pub(super) use table::{is_table_line, render_table_block};
use table::{is_table_row, is_table_sep, render_table_row};
use wrap::{build_wrapped_lines, wrap_spans};

pub(super) fn parse_inline(text: &str) -> Vec<Span<'static>> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if i + 1 < chars.len() && chars[i] == '*' && chars[i+1] == '*' {
            if !buf.is_empty() { spans.push(Span::raw(std::mem::take(&mut buf))); }
            i += 2;
            while i < chars.len() && !(i + 1 < chars.len() && chars[i] == '*' && chars[i+1] == '*') {
                buf.push(chars[i]); i += 1;
            }
            spans.push(Span::styled(std::mem::take(&mut buf), Style::default().fg(theme::get_rose()).add_modifier(Modifier::BOLD)));
            i += 2;
        } else if chars[i] == '`' {
            if !buf.is_empty() { spans.push(Span::raw(std::mem::take(&mut buf))); }
            i += 1;
            while i < chars.len() && chars[i] != '`' { buf.push(chars[i]); i += 1; }
            spans.push(Span::styled(std::mem::take(&mut buf), Style::default().fg(theme::get_foam()).add_modifier(Modifier::BOLD)));
            if i < chars.len() { i += 1; }
        } else if chars[i] == '*' || chars[i] == '_' {
            let delim = chars[i];
            if !buf.is_empty() { spans.push(Span::raw(std::mem::take(&mut buf))); }
            i += 1;
            while i < chars.len() && chars[i] != delim { buf.push(chars[i]); i += 1; }
            spans.push(Span::styled(std::mem::take(&mut buf), Style::default().fg(theme::get_subtle()).add_modifier(Modifier::ITALIC)));
            if i < chars.len() { i += 1; }
        } else {
            buf.push(chars[i]); i += 1;
        }
    }
    if !buf.is_empty() { spans.push(Span::styled(buf, Style::default().fg(theme::get_text()))); }
    spans
}

fn is_hr(s: &str) -> bool {
    let t = s.trim();
    (t.starts_with("---") || t.starts_with("===") || t.starts_with("***"))
        && t.chars().collect::<std::collections::HashSet<_>>().len() == 1
}

pub(super) fn render_md_line_wrapped(raw: &str, in_code: bool, width: usize) -> Vec<Line<'static>> {
    let trimmed = raw.trim_end();
    let width = width.max(8);

    if in_code || is_hr(trimmed) || is_table_line(trimmed) {
        return vec![render_md_line(trimmed, in_code)];
    }

    let heading = if let Some(r) = trimmed.strip_prefix("### ") {
        Some((r, Style::default().fg(theme::get_foam()).add_modifier(Modifier::BOLD)))
    } else if let Some(r) = trimmed.strip_prefix("## ") {
        Some((r, Style::default().fg(theme::get_rose()).add_modifier(Modifier::BOLD)))
    } else if let Some(r) = trimmed.strip_prefix("# ") {
        Some((r, Style::default().fg(theme::get_gold()).add_modifier(Modifier::BOLD)))
    } else {
        None
    };
    if let Some((text, style)) = heading {
        let hang = 2;
        let segs = wrap_spans(&[Span::styled(text.to_string(), style)], width.saturating_sub(hang).max(1));
        return build_wrapped_lines("  ", Style::default(), segs, hang);
    }

    let (prefix, body) = if let Some(r) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
        ("  • ", r)
    } else if let Some(r) = trimmed.strip_prefix("  - ").or_else(|| trimmed.strip_prefix("  * ")) {
        ("    ◦ ", r)
    } else if let Some(r) = trimmed.strip_prefix("    - ").or_else(|| trimmed.strip_prefix("    * ")) {
        ("      · ", r)
    } else {
        ("  ", trimmed)
    };
    let hang = prefix.chars().count();
    let body_spans = parse_inline(body);
    let segs = wrap_spans(&body_spans, width.saturating_sub(hang).max(1));
    build_wrapped_lines(prefix, Style::default().fg(theme::get_pine()), segs, hang)
}

pub(super) fn render_md_line(raw: &str, in_code: bool) -> Line<'static> {
    let trimmed = raw.trim_end();
    if in_code {
        return Line::from(vec![
            Span::styled("  │ ", Style::default().fg(theme::get_overlay())),
            Span::styled(trimmed.to_string(), Style::default().fg(theme::get_gold())),
        ]);
    }
    if is_hr(trimmed) {
        return Line::from(Span::styled(
            "  ────────────────────────────────────────",
            Style::default().fg(theme::get_overlay()),
        ));
    }
    if is_table_sep(trimmed) {
        return Line::from(Span::styled(
            "  ─────────────────────────────────────────",
            Style::default().fg(theme::get_overlay()).add_modifier(Modifier::DIM),
        ));
    }
    if is_table_row(trimmed) {
        return render_table_row(trimmed);
    }
    if let Some(line) = find_heading_line(trimmed) {
        return line;
    }
    build_body_line(trimmed)
}

fn find_heading_line(trimmed: &str) -> Option<Line<'static>> {
    if let Some(r) = trimmed.strip_prefix("### ") {
        return Some(Line::from(Span::styled(format!("  {r}"), Style::default().fg(theme::get_foam()).add_modifier(Modifier::BOLD))));
    }
    if let Some(r) = trimmed.strip_prefix("## ") {
        return Some(Line::from(Span::styled(format!("  {r}"), Style::default().fg(theme::get_rose()).add_modifier(Modifier::BOLD))));
    }
    if let Some(r) = trimmed.strip_prefix("# ") {
        return Some(Line::from(Span::styled(format!("  {r}"), Style::default().fg(theme::get_gold()).add_modifier(Modifier::BOLD))));
    }
    None
}

fn build_body_line(trimmed: &str) -> Line<'static> {
    let (pre, body) = if let Some(r) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
        ("  • ".to_string(), r)
    } else if let Some(r) = trimmed.strip_prefix("  - ").or_else(|| trimmed.strip_prefix("  * ")) {
        ("    ◦ ".to_string(), r)
    } else if let Some(r) = trimmed.strip_prefix("    - ").or_else(|| trimmed.strip_prefix("    * ")) {
        ("      · ".to_string(), r)
    } else {
        ("  ".to_string(), trimmed)
    };
    let mut spans = vec![Span::styled(pre, Style::default().fg(theme::get_pine()))];
    spans.extend(parse_inline(body));
    Line::from(spans)
}
