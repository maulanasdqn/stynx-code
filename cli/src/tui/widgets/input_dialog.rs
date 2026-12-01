use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Widget, Wrap},
};

use crate::tui::theme;
use crate::tui::widgets::toast::wrap_plain;

pub struct InputDialog<'a> {
    pub title: &'a str,
    pub prompt: &'a str,
    pub buffer: &'a str,
}

impl<'a> InputDialog<'a> {
    pub fn new(title: &'a str, prompt: &'a str, buffer: &'a str) -> Self {
        Self { title, prompt, buffer }
    }
}

impl<'a> Widget for InputDialog<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let w = 76.min(area.width.saturating_sub(4));
        let lines = self.render_lines(w.saturating_sub(2) as usize);
        let content = Paragraph::new(lines.clone()).wrap(Wrap { trim: false }).line_count(w.saturating_sub(2)) as u16;
        let h = (content + 2).min(area.height.saturating_sub(2));
        let x = area.x + (area.width.saturating_sub(w)) / 2;
        let y = area.y + (area.height.saturating_sub(h)) / 2;
        let rect = Rect { x, y, width: w, height: h };
        Clear.render(rect, buf);

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme::get_border_active()))
            .style(Style::default().bg(theme::get_background_panel()))
            .title(Span::styled(
                format!(" {} ", self.title),
                Style::default().fg(theme::get_text()).add_modifier(Modifier::BOLD),
            ));
        let inner = block.inner(rect);
        block.render(rect, buf);

        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .style(Style::default().bg(theme::get_background_panel()))
            .render(inner, buf);
    }
}

impl<'a> InputDialog<'a> {
    fn render_lines(&self, width: usize) -> Vec<Line<'static>> {
        let mut lines = vec![
            Line::from(""),
        ];
        lines.extend(self.build_prompt_lines(width));
        lines.extend(self.build_entry_lines());
        lines
    }

    fn build_prompt_lines(&self, width: usize) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        let style = Style::default().fg(theme::get_text()).bg(theme::get_background_panel());
        for line in self.prompt.lines() {
            let body = line.trim_start();
            let lead = 2 + line.len() - body.len();
            let hang = if body.starts_with("• ") { 2 } else { 0 };
            let rows = wrap_plain(body, width.saturating_sub(lead + hang).max(10));
            for (i, row) in rows.into_iter().enumerate() {
                let indent = if i == 0 { lead } else { lead + hang };
                lines.push(Line::from(Span::styled(format!("{}{row}", " ".repeat(indent)), style)));
            }
        }
        lines
    }

    fn build_entry_lines(&self) -> Vec<Line<'static>> {
        vec![
            Line::from(""),
            Line::from(vec![
                Span::styled(
                    "  › ",
                    Style::default().fg(theme::get_accent()).bg(theme::get_background_panel()),
                ),
                Span::styled(
                    self.buffer.to_string(),
                    Style::default()
                        .fg(theme::get_text())
                        .bg(theme::get_background_panel())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "▏",
                    Style::default().fg(theme::get_accent()).bg(theme::get_background_panel()),
                ),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                "  enter  confirm   esc  cancel ".to_string(),
                Style::default().fg(theme::get_text_muted()).bg(theme::get_background_panel()),
            )),
        ]
    }
}
