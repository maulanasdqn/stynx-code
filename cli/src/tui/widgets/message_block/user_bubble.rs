use ratatui::{
    style::Style,
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::tui::theme;
use crate::tui::widgets::toast::wrap_plain;

use super::card::CARD_MARGIN;

const BUBBLE_SHARE: usize = 3;
const BUBBLE_PARTS: usize = 4;
const MIN_BUBBLE_WIDTH: usize = 12;

fn wrap_bubble_rows(content: &str, width: usize) -> Vec<String> {
    let max_width = (width * BUBBLE_SHARE / BUBBLE_PARTS).max(MIN_BUBBLE_WIDTH);
    content
        .lines()
        .flat_map(|raw| {
            let rows = wrap_plain(raw.trim_end(), max_width.saturating_sub(2).max(1));
            if rows.is_empty() { vec![String::new()] } else { rows }
        })
        .collect()
}

fn build_edge_line(glyph: &str, bubble_width: usize, width: usize) -> Line<'static> {
    let indent = width.saturating_sub(bubble_width + CARD_MARGIN);
    Line::from(vec![
        Span::raw(" ".repeat(indent)),
        Span::styled(glyph.repeat(bubble_width), Style::default().fg(theme::get_primary())),
    ])
}

pub(super) fn render_user_bubble(content: &str, width: usize) -> Vec<Line<'static>> {
    let rows = wrap_bubble_rows(content, width);
    let text_width = rows.iter().map(|row| row.width()).max().unwrap_or(0);
    let bubble_width = text_width + 2;
    let indent = width.saturating_sub(bubble_width + CARD_MARGIN);
    let primary = theme::get_primary();
    let style = Style::default().fg(theme::compute_contrast_text(primary)).bg(primary);
    let mut lines = vec![build_edge_line("▄", bubble_width, width)];
    for row in rows {
        let fill = text_width.saturating_sub(row.width());
        lines.push(Line::from(vec![
            Span::raw(" ".repeat(indent)),
            Span::styled(format!(" {row}{} ", " ".repeat(fill)), style),
        ]));
    }
    lines.push(build_edge_line("▀", bubble_width, width));
    lines
}
