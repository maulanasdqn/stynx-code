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

pub struct InputBox<'a> {
    pub state: &'a InputState,
    pub focused: bool,
}

impl<'a> InputBox<'a> {
    pub fn new(state: &'a InputState, focused: bool) -> Self {
        Self { state, focused }
    }
}

fn build_hint_line() -> Line<'static> {
    let key = Style::default().fg(theme::get_text());
    let label = Style::default().fg(theme::get_text_muted());
    Line::from(vec![
        Span::styled(" ↵ ", key),
        Span::styled("send  ", label),
        Span::styled("⇧↵ ", key),
        Span::styled("newline  ", label),
        Span::styled("esc ", key),
        Span::styled("stop ", label),
    ])
    .right_aligned()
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
        let border_color = if self.focused { theme::get_border_active() } else { theme::get_border() };
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(border_color))
            .title_bottom(build_hint_line())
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
}

impl<'a> Widget for InputBox<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = self.build_frame_block();
        let inner = block.inner(area);

        let text_width = usize::from(inner.width.saturating_sub(2)).max(1);
        let visible_rows = usize::from(inner.height).max(1);

        if self.state.buffer.is_empty() {
            Paragraph::new(self.build_placeholder_line())
                .block(block)
                .style(Style::default().bg(theme::get_background()))
                .render(area, buf);
            if self.focused && inner.width > 1 && inner.height > 0 {
                buf[(inner.x + 1, inner.y)].set_style(Style::default().bg(theme::get_primary()).fg(theme::get_background()));
            }
            return;
        }

        let wrapped = wrap(&self.state.buffer, self.state.cursor_pos, text_width);
        let top = (wrapped.cursor_row + 1).saturating_sub(visible_rows);

        Paragraph::new(self.build_visible_lines(&wrapped, top..top + visible_rows))
            .block(block)
            .style(Style::default().bg(theme::get_background()))
            .render(area, buf);

        if self.focused && inner.width > 0 && inner.height > 0 {
            paint_cursor(buf, inner, (wrapped.cursor_col, wrapped.cursor_row - top));
        }
    }
}
