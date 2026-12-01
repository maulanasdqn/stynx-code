use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph, Widget},
};

use crate::tui::state::InputState;
use crate::tui::theme;

pub struct SlashPopover<'a> {
    pub state: &'a InputState,
    pub anchor: Rect,
}

impl<'a> SlashPopover<'a> {
    pub fn new(state: &'a InputState, anchor: Rect) -> Self {
        Self { state, anchor }
    }
}

impl<'a> SlashPopover<'a> {
    fn compute_column_widths(&self) -> (usize, usize) {
        let max_cmd = self
            .state
            .slash_matches
            .iter()
            .map(|(c, _)| c.len())
            .max()
            .unwrap_or(8);
        let max_desc = self
            .state
            .slash_matches
            .iter()
            .map(|(_, d)| d.len())
            .max()
            .unwrap_or(20);
        (max_cmd, max_desc)
    }

    fn build_match_lines(&self, widths: (usize, usize), max_show: usize) -> Vec<Line<'static>> {
        let (max_cmd, max_desc) = widths;
        let mut lines: Vec<Line<'static>> = Vec::new();
        let selected = self.state.slash_selected.min(self.state.slash_matches.len().saturating_sub(1));
        for (i, (cmd, desc)) in self.state.slash_matches.iter().take(max_show).enumerate() {
            let is_sel = i == selected;
            let bg = if is_sel { theme::get_background_element() } else { theme::get_background_panel() };
            let marker = if is_sel { "▌ " } else { "  " };
            let cmd_padded = format!("{:width$}", cmd, width = max_cmd);
            lines.push(Line::from(vec![
                Span::styled(marker, Style::default().fg(theme::get_primary())),
                Span::styled(format!("{cmd_padded}  "), Style::default().fg(theme::get_text()).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{desc:<max_desc$} "), Style::default().fg(theme::get_text_muted())),
            ]).style(Style::default().bg(bg)));
        }
        lines
    }
}

impl<'a> Widget for SlashPopover<'a> {
    fn render(self, _area: Rect, buf: &mut Buffer) {
        if self.state.slash_matches.is_empty() { return; }
        let max_show = 8usize;
        let count = self.state.slash_matches.len().min(max_show) as u16;
        let (max_cmd, max_desc) = self.compute_column_widths();
        let inner_w = (max_cmd + max_desc + 7) as u16;
        let width = inner_w.min(self.anchor.width.saturating_sub(2)).max(20);
        let height = count + 2;

        let x = self.anchor.x + 1;
        let y = self.anchor.y.saturating_sub(height);
        if y < 1 { return; }
        let rect = Rect { x, y, width, height };
        Clear.render(rect, buf);

        buf.set_style(rect, Style::default().bg(theme::get_background_panel()));
        let inner = Rect { x: rect.x + 1, y: rect.y + 1, width: rect.width.saturating_sub(2), height: rect.height.saturating_sub(2) };

        Paragraph::new(self.build_match_lines((max_cmd, max_desc), max_show))
            .style(Style::default().bg(theme::get_background_panel()))
            .render(inner, buf);
    }
}
