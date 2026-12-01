mod option_list;

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Widget},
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
        let title = Line::from(Span::styled(
            self.title.to_string(),
            Style::default().fg(theme::get_text()).add_modifier(Modifier::BOLD),
        ));
        buf.set_line(area.x, area.y, &title, area.width);
    }

    fn render_query(&self, area: Rect, buf: &mut Buffer) {
        let band = theme::get_background_element();
        buf.set_style(area, Style::default().bg(band));
        let text = if self.query.is_empty() {
            Span::styled("type to filter…", Style::default().fg(theme::get_text_muted()))
        } else {
            Span::styled(format!("{}▏", self.query), Style::default().fg(theme::get_text()))
        };
        let line = Line::from(vec![Span::styled(" ⌕  ", Style::default().fg(theme::get_text_muted())), text]);
        buf.set_line(area.x, area.y, &line, area.width);
    }

    fn render_footer(&self, area: Rect, buf: &mut Buffer) {
        buf.set_line(area.x, area.y, &build_footer_line(self.footer_hint), area.width);
    }
}

fn build_footer_line(footer_hint: Option<&str>) -> Line<'static> {
    let key_style = Style::default().fg(theme::get_text());
    let label_style = Style::default().fg(theme::get_text_muted());
    let mut spans = vec![
        Span::styled("↑↓", key_style),
        Span::styled(" navigate   ", label_style),
        Span::styled("↵", key_style),
        Span::styled(" select   ", label_style),
        Span::styled("esc", key_style),
        Span::styled(" close", label_style),
    ];
    if let Some(hint) = footer_hint {
        spans.push(Span::styled(format!("   {hint}"), label_style));
    }
    Line::from(spans)
}

impl<'a> Widget for DialogSelect<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let dialog = Self::compute_dialog_rect(area);
        Clear.render(dialog, buf);
        buf.set_style(dialog, Style::default().bg(theme::get_background_panel()));
        let inner = Rect {
            x: dialog.x + 2,
            y: dialog.y + 1,
            width: dialog.width.saturating_sub(4),
            height: dialog.height.saturating_sub(2),
        };

        let rows = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);

        self.render_title(rows[0], buf);
        self.render_query(rows[2], buf);
        self.render_options(rows[4], buf);
        self.render_footer(rows[6], buf);
    }
}
