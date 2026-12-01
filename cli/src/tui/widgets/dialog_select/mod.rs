mod option_list;

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Widget},
};

use crate::tui::state::DialogOption;
use crate::tui::theme;

pub struct DialogSelect<'a> {
    pub title: &'a str,
    pub query: &'a str,
    pub options: &'a [DialogOption],
    pub selected: usize,
    pub current_value: Option<&'a str>,
    pub footer_hint: Option<&'a str>,
}

impl<'a> DialogSelect<'a> {
    pub fn new(
        title: &'a str,
        query: &'a str,
        options: &'a [DialogOption],
        selected: usize,
    ) -> Self {
        Self {
            title,
            query,
            options,
            selected,
            current_value: None,
            footer_hint: None,
        }
    }

    pub fn with_current(mut self, v: Option<&'a str>) -> Self {
        self.current_value = v;
        self
    }

    pub fn with_footer(mut self, h: Option<&'a str>) -> Self {
        self.footer_hint = h;
        self
    }

    fn compute_dialog_rect(area: Rect) -> Rect {
        let target_w = 78.min(area.width.saturating_sub(4));
        let target_h = 22.min(area.height.saturating_sub(4));
        let x = area.x + (area.width.saturating_sub(target_w)) / 2;
        let y = area.y + (area.height.saturating_sub(target_h)) / 2;
        Rect { x, y, width: target_w, height: target_h }
    }

    fn render_title(&self, area: Rect, buf: &mut Buffer) {
        Paragraph::new(Line::from(Span::styled(
            format!(" {} ", self.title),
            Style::default()
                .fg(theme::get_text())
                .bg(theme::get_background_panel())
                .add_modifier(Modifier::BOLD),
        )))
        .style(Style::default().bg(theme::get_background_panel()))
        .render(area, buf);
    }

    fn render_query(&self, area: Rect, buf: &mut Buffer) {
        let query_display = if self.query.is_empty() {
            Line::from(vec![
                Span::styled("  › ", Style::default().fg(theme::get_accent()).bg(theme::get_background_panel())),
                Span::styled(
                    "type to filter…",
                    Style::default()
                        .fg(theme::get_text_muted())
                        .bg(theme::get_background_panel())
                        .add_modifier(Modifier::ITALIC),
                ),
            ])
        } else {
            Line::from(vec![
                Span::styled("  › ", Style::default().fg(theme::get_accent()).bg(theme::get_background_panel())),
                Span::styled(
                    self.query.to_string(),
                    Style::default().fg(theme::get_text()).bg(theme::get_background_panel()),
                ),
                Span::styled("▏", Style::default().fg(theme::get_accent()).bg(theme::get_background_panel())),
            ])
        };
        Paragraph::new(query_display)
            .style(Style::default().bg(theme::get_background_panel()))
            .render(area, buf);
    }

    fn render_footer(&self, area: Rect, buf: &mut Buffer) {
        let footer = build_footer_line(self.footer_hint);
        for x in area.x..area.x + area.width {
            buf[(x, area.y)].set_style(Style::default().bg(theme::get_background_element()));
        }
        Paragraph::new(footer)
            .style(Style::default().bg(theme::get_background_element()))
            .render(area, buf);
    }
}

fn render_divider(area: Rect, buf: &mut Buffer) {
    let divider_line = "─".repeat(area.width as usize);
    Paragraph::new(Line::from(Span::styled(
        divider_line,
        Style::default().fg(theme::get_border()).bg(theme::get_background_panel()),
    )))
    .render(area, buf);
}

fn build_footer_line(footer_hint: Option<&str>) -> Line<'static> {
    let key_style = Style::default().fg(theme::get_text()).bg(theme::get_background_panel());
    let label_style = Style::default().fg(theme::get_text_muted()).bg(theme::get_background_panel());
    let close_label = match footer_hint {
        Some(hint) => format!("close   {hint}"),
        None => "close".to_string(),
    };
    Line::from(vec![
        Span::styled(" ↑↓ ", key_style),
        Span::styled("navigate ", label_style),
        Span::styled("↵ ", key_style),
        Span::styled("select ", label_style),
        Span::styled("esc ", key_style),
        Span::styled(close_label, label_style),
    ])
}

impl<'a> Widget for DialogSelect<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let dialog = Self::compute_dialog_rect(area);
        Clear.render(dialog, buf);

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme::get_border_active()))
            .style(Style::default().bg(theme::get_background_panel()));
        let inner = block.inner(dialog);
        block.render(dialog, buf);

        let rows = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);

        self.render_title(rows[0], buf);
        self.render_query(rows[1], buf);
        render_divider(rows[2], buf);
        self.render_options(rows[3], buf);
        self.render_footer(rows[4], buf);
    }
}
