use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph, Widget},
};
use unicode_width::UnicodeWidthStr;

use crate::tui::state::PermissionChoice;
use crate::tui::theme;
use crate::tui::widgets::toast::wrap_plain;

const MAX_COMMAND_LINES: usize = 6;
const CHROME_ROWS: usize = 5;
const TEXT_INDENT: u16 = 5;

pub struct PermissionDialog<'a> {
    pub tool_name: &'a str,
    pub description: &'a str,
    pub choice: PermissionChoice,
}

impl<'a> PermissionDialog<'a> {
    pub fn new(tool_name: &'a str, description: &'a str, choice: PermissionChoice) -> Self {
        Self { tool_name, description, choice }
    }

    fn build_command_rows(&self, width: usize) -> Vec<String> {
        let rows: Vec<String> = self
            .description
            .lines()
            .flat_map(|line| wrap_plain(line.trim_end(), width.max(8)))
            .collect();
        let mut rows: Vec<String> = rows.into_iter().take(MAX_COMMAND_LINES).collect();
        if rows.is_empty() {
            rows.push(String::new());
        }
        rows
    }

    fn build_title_line(&self, width: usize) -> Line<'static> {
        let title = "Permission required";
        let tool = self.tool_name.to_string();
        let gap = width.saturating_sub(3 + title.width() + tool.width() + 1);
        Line::from(vec![
            Span::styled("⚠  ", Style::default().fg(theme::get_warning())),
            Span::styled(title, Style::default().fg(theme::get_text()).add_modifier(Modifier::BOLD)),
            Span::raw(" ".repeat(gap)),
            Span::styled(tool, Style::default().fg(theme::get_accent()).add_modifier(Modifier::BOLD)),
        ])
    }

    fn build_button_spans(&self) -> Vec<Span<'static>> {
        let options = [
            (PermissionChoice::Once, "Allow once"),
            (PermissionChoice::Always, "Allow always"),
            (PermissionChoice::Reject, "Reject"),
        ];
        let primary = theme::get_primary();
        let mut spans = Vec::new();
        for (value, label) in options {
            let style = if value == self.choice {
                Style::default().fg(theme::compute_contrast_text(primary)).bg(primary).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::get_text()).bg(theme::get_background_element())
            };
            spans.push(Span::styled(format!(" {label} "), style));
            spans.push(Span::raw("  "));
        }
        spans
    }
}

fn build_hint_line() -> Line<'static> {
    let key = Style::default().fg(theme::get_text());
    let label = Style::default().fg(theme::get_text_muted());
    Line::from(vec![
        Span::styled("←→", key),
        Span::styled(" select   ", label),
        Span::styled("↵", key),
        Span::styled(" confirm", label),
    ])
}

fn paint_card(card: Rect, buf: &mut Buffer, bar: Color) {
    let panel = theme::get_background_panel();
    for y in card.y..card.y + card.height {
        for x in card.x..card.x + card.width {
            buf[(x, y)].set_style(Style::default().bg(panel));
        }
        buf[(card.x, y)].set_symbol("▌");
        buf[(card.x, y)].set_style(Style::default().fg(bar).bg(panel));
    }
}

fn paint_command_band(area: Rect, buf: &mut Buffer, rows: &[String]) {
    let band = theme::get_background_element();
    for (offset, row) in rows.iter().enumerate() {
        let y = area.y + u16::try_from(offset).unwrap_or(0);
        for x in area.x..area.x + area.width {
            buf[(x, y)].set_style(Style::default().bg(band));
        }
        buf.set_string(area.x + 1, y, row, Style::default().fg(theme::get_text()).bg(band));
    }
}

impl<'a> Widget for PermissionDialog<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let card_width = area.width.saturating_sub(2);
        let text_width = usize::from(card_width.saturating_sub(TEXT_INDENT + 3));
        let rows = self.build_command_rows(text_width);
        let height = u16::try_from(rows.len() + CHROME_ROWS).unwrap_or(area.height).min(area.height);
        let band_area = Rect { y: area.y + area.height - height, height, ..area };
        Clear.render(band_area, buf);
        buf.set_style(band_area, Style::default().bg(theme::get_background()));
        let card = Rect { x: area.x + 1, width: card_width, ..band_area };
        paint_card(card, buf, theme::get_warning());

        let inner_x = card.x + 2;
        let inner_width = card.width.saturating_sub(4);
        buf.set_line(inner_x, card.y + 1, &self.build_title_line(usize::from(inner_width)), inner_width);
        let band = Rect { x: card.x + TEXT_INDENT - 1, y: card.y + 2, width: card.width.saturating_sub(TEXT_INDENT + 1), height: 0 };
        paint_command_band(band, buf, &rows);

        let button_row = card.y + card.height - 2;
        let buttons = Line::from(self.build_button_spans());
        buf.set_line(card.x + TEXT_INDENT - 1, button_row, &buttons, inner_width);
        let hint = build_hint_line();
        let hint_width = u16::try_from(hint.width()).unwrap_or(u16::MAX);
        if inner_width > hint_width + u16::try_from(buttons.width()).unwrap_or(u16::MAX) + 2 {
            Paragraph::new(hint).render(Rect { x: card.x + card.width - hint_width - 2, y: button_row, width: hint_width, height: 1 }, buf);
        }
    }
}
