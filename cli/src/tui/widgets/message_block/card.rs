use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::tui::theme;

pub(super) const CARD_MARGIN: usize = 1;
const CARD_CHROME: usize = 4;

#[derive(Default)]
pub(super) struct CardRow {
    pub(super) left: Vec<Span<'static>>,
    pub(super) right: Vec<Span<'static>>,
    pub(super) fill: Option<Color>,
}

impl CardRow {
    pub(super) fn from_left(left: Vec<Span<'static>>) -> Self {
        Self { left, ..Self::default() }
    }
}

pub(super) fn compute_card_text_width(width: usize) -> usize {
    width.saturating_sub(CARD_MARGIN * 2 + CARD_CHROME).max(8)
}

fn paint_spans(spans: Vec<Span<'static>>, fill: Color) -> Vec<Span<'static>> {
    spans
        .into_iter()
        .map(|span| {
            let style = if span.style.bg.is_some() { span.style } else { span.style.bg(fill) };
            Span::styled(span.content, style)
        })
        .collect()
}

fn measure_spans(spans: &[Span<'static>]) -> usize {
    spans.iter().map(|span| span.content.width()).sum()
}

pub(super) fn build_card_line(row: CardRow, width: usize, bar: Color) -> Line<'static> {
    let panel = theme::get_background_panel();
    let fill = row.fill.unwrap_or(panel);
    let inner = width.saturating_sub(CARD_MARGIN * 2);
    let used = 2 + measure_spans(&row.left) + measure_spans(&row.right) + 1;
    let gap = inner.saturating_sub(used);
    let mut spans = vec![
        Span::raw(" ".repeat(CARD_MARGIN)),
        Span::styled("▌", Style::default().fg(bar).bg(panel)),
        Span::styled(" ", Style::default().bg(fill)),
    ];
    spans.extend(paint_spans(row.left, fill));
    spans.push(Span::styled(" ".repeat(gap), Style::default().bg(fill)));
    spans.extend(paint_spans(row.right, fill));
    spans.push(Span::styled(" ", Style::default().bg(fill)));
    Line::from(spans)
}

pub(super) fn build_card(rows: Vec<CardRow>, width: usize, bar: Color) -> Vec<Line<'static>> {
    rows.into_iter().map(|row| build_card_line(row, width, bar)).collect()
}
