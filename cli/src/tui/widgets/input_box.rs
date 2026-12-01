use std::ops::Range;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Widget},
};

use crate::tui::state::InputState;
use crate::tui::theme;
use crate::tui::widgets::input_wrap::{wrap, Wrapped};

pub const COMPOSER_CHROME_ROWS: u16 = 3;

pub struct InputBox<'a> {
    pub state: &'a InputState,
    pub focused: bool,
}

impl<'a> InputBox<'a> {
    pub fn new(state: &'a InputState, focused: bool) -> Self {
        Self { state, focused }
    }
}

fn build_hint_spans(hints: &[(&'static str, &'static str)]) -> Vec<Span<'static>> {
    let key = Style::default().fg(theme::get_text());
    let label = Style::default().fg(theme::get_text_muted());
    let mut spans = Vec::new();
    for (index, (shortcut, action)) in hints.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw("   "));
        }
        spans.push(Span::styled(*shortcut, key));
        spans.push(Span::styled(format!(" {action}"), label));
    }
    spans
}

fn paint_cursor(buf: &mut Buffer, inner: Rect, cursor: (usize, usize)) {
    let (col, row) = cursor;
    let cx = inner.x.saturating_add(1).saturating_add(u16::try_from(col).unwrap_or(u16::MAX));
    let cy = inner.y.saturating_add(u16::try_from(row).unwrap_or(u16::MAX));
    let right = inner.x.saturating_add(inner.width);
    let bottom = inner.y.saturating_add(inner.height);
    if cx < right && cy < bottom {
        buf[(cx, cy)].set_style(Style::default().bg(theme::get_primary()).fg(theme::get_background()));
    }
}

impl<'a> InputBox<'a> {
    fn build_frame_block(&self) -> Block<'static> {
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme::get_border()))
    }

    fn render_hint_row(&self, row: Rect, buf: &mut Buffer) {
        let left = Line::from(build_hint_spans(&[("@", "files"), ("/", "commands")]));
        let right_hints: &[(&'static str, &'static str)] = if self.focused { &[("⇧↵", "newline"), ("↵", "send")] } else { &[("esc", "stop")] };
        let right = Line::from(build_hint_spans(right_hints));
        buf.set_line(row.x + 1, row.y, &left, row.width.saturating_sub(1));
        let right_width = u16::try_from(right.width()).unwrap_or(u16::MAX);
        if row.width > u16::try_from(left.width()).unwrap_or(u16::MAX) + right_width + 4 {
            buf.set_line(row.x + row.width - right_width - 1, row.y, &right, right_width);
        }
    }

    fn build_placeholder_line(&self) -> Line<'static> {
        let placeholder = if self.state.suggestion.is_empty() {
            " Ask stynx…".to_string()
        } else {
            format!(" {}", self.state.suggestion)
        };
        Line::from(Span::styled(placeholder, Style::default().fg(theme::get_text_muted())))
    }

    fn build_visible_lines(&self, wrapped: &Wrapped, visible: Range<usize>) -> Vec<Line<'static>> {
        let text_style = Style::default().fg(theme::get_text());
        let last_row = wrapped.rows.len().saturating_sub(1);
        wrapped
            .rows
            .iter()
            .enumerate()
            .skip(visible.start)
            .take(visible.len())
            .map(|(i, row)| {
                let mut spans = vec![Span::styled(format!(" {row}"), text_style)];
                if i == last_row && !self.state.suggestion.is_empty() {
                    spans.push(Span::styled(
                        self.state.suggestion.clone(),
                        Style::default().fg(theme::get_muted()).add_modifier(Modifier::DIM),
                    ));
                }
                Line::from(spans)
            })
            .collect()
    }

    fn render_text(&self, text_area: Rect, buf: &mut Buffer) {
        if self.state.buffer.is_empty() {
            Paragraph::new(self.build_placeholder_line()).render(text_area, buf);
            if self.focused && text_area.width > 1 && text_area.height > 0 {
                paint_cursor(buf, text_area, (0, 0));
            }
            return;
        }
        let text_width = usize::from(text_area.width.saturating_sub(2)).max(1);
        let visible_rows = usize::from(text_area.height).max(1);
        let wrapped = wrap(&self.state.buffer, self.state.cursor_pos, text_width);
        let top = (wrapped.cursor_row + 1).saturating_sub(visible_rows);
        Paragraph::new(self.build_visible_lines(&wrapped, top..top + visible_rows)).render(text_area, buf);
        if self.focused && text_area.width > 0 {
            paint_cursor(buf, text_area, (wrapped.cursor_col, wrapped.cursor_row - top));
        }
    }
}

impl<'a> Widget for InputBox<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = self.build_frame_block();
        let inner = block.inner(area);
        block.render(area, buf);
        if inner.height < 2 {
            self.render_text(inner, buf);
            return;
        }
        let text_area = Rect { height: inner.height - 1, ..inner };
        let hint_row = Rect { y: inner.y + inner.height - 1, height: 1, ..inner };
        self.render_text(text_area, buf);
        self.render_hint_row(hint_row, buf);
    }
}
