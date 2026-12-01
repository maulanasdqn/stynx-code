use ratatui::{
    style::Style,
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::tui::theme;
use crate::tui::widgets::toast::wrap_plain;

use super::card::{CARD_MARGIN, Surface};

const BUBBLE_SHARE: usize = 3;
const BUBBLE_PARTS: usize = 4;
const MIN_BUBBLE_WIDTH: usize = 12;
const BUBBLE_PADDING: usize = 4;

fn wrap_bubble_rows(content: &str, width: usize) -> Vec<String> {
    let max_width = (width * BUBBLE_SHARE / BUBBLE_PARTS).max(MIN_BUBBLE_WIDTH);
    content
        .lines()
        .flat_map(|raw| {
            let rows = wrap_plain(raw.trim_end(), max_width.saturating_sub(BUBBLE_PADDING).max(1));
            if rows.is_empty() { vec![String::new()] } else { rows }
        })
        .collect()
}

pub(super) fn render_user_bubble(content: &str, width: usize) -> Vec<Line<'static>> {
    let rows = wrap_bubble_rows(content, width);
    let text_width = rows.iter().map(|row| row.width()).max().unwrap_or(0);
    let bubble_width = text_width + BUBBLE_PADDING;
    let surface = Surface {
        indent: width.saturating_sub(bubble_width + CARD_MARGIN),
        width: bubble_width,
        fill: theme::get_background_element(),
    };
    let style = Style::default().fg(theme::get_text());
    let mut lines = vec![surface.build_top_edge()];
    lines.extend(rows.into_iter().map(|row| surface.build_line(vec![Span::styled(row, style)])));
    lines.push(surface.build_bottom_edge());
    lines
}
