use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};

use crate::tui::state::{DialogOption, filter_options};
use crate::tui::theme;

use super::DialogSelect;

struct OptionRow {
    line: Line<'static>,
    background: Color,
}

impl DialogSelect<'_> {
    pub(super) fn render_options(&self, list_area: Rect, buf: &mut Buffer) {
        let filtered = filter_options(self.options, self.query);
        let visible = list_area.height as usize;
        let selected_clamped = self.selected.min(filtered.len().saturating_sub(1));
        let scroll = compute_scroll(filtered.len(), visible, selected_clamped);

        let mut lines: Vec<Line<'static>> = Vec::new();
        let mut last_category: Option<String> = None;
        for (i, &orig_idx) in filtered.iter().enumerate().skip(scroll).take(visible) {
            let opt = &self.options[orig_idx];
            push_category_line(opt, &mut last_category, &mut lines);

            let is_selected = i == selected_clamped;
            let is_current = self
                .current_value
                .map(|c| c == opt.value.as_str())
                .unwrap_or(false);
            let row = build_option_row(opt, is_selected, is_current);
            let row_y = list_area.y + (i - scroll) as u16;
            if row_y >= list_area.y + list_area.height {
                break;
            }
            let row_area = Rect { x: list_area.x, y: row_y, width: list_area.width, height: 1 };
            render_option_row(row, row_area, buf);
        }

        let _ = lines;
    }
}

fn compute_scroll(filtered_len: usize, visible: usize, selected_clamped: usize) -> usize {
    if filtered_len <= visible {
        0
    } else if selected_clamped < visible / 2 {
        0
    } else if selected_clamped + visible / 2 >= filtered_len {
        filtered_len - visible
    } else {
        selected_clamped - visible / 2
    }
}

fn push_category_line(opt: &DialogOption, last_category: &mut Option<String>, lines: &mut Vec<Line<'static>>) {
    if opt.category == *last_category {
        return;
    }
    if let Some(cat) = &opt.category {
        lines.push(Line::from(Span::styled(
            format!("  {cat}"),
            Style::default()
                .fg(theme::get_text_muted())
                .bg(theme::get_background_panel())
                .add_modifier(Modifier::DIM | Modifier::ITALIC),
        )));
    }
    *last_category = opt.category.clone();
}

fn build_option_row(opt: &DialogOption, is_selected: bool, is_current: bool) -> OptionRow {
    let row_bg = if is_selected {
        theme::get_background_menu()
    } else {
        theme::get_background_panel()
    };
    let arrow_span = build_arrow_span(is_selected, is_current, row_bg);
    let title_style = build_title_style(opt.disabled, is_selected, row_bg);

    let mut spans = vec![arrow_span, Span::styled(opt.title.clone(), title_style)];
    if let Some(desc) = &opt.description {
        spans.push(Span::styled(
            format!("  {desc}"),
            Style::default()
                .fg(theme::get_text_muted())
                .bg(row_bg)
                .add_modifier(Modifier::DIM),
        ));
    }
    if let Some(footer) = &opt.footer {
        spans.push(Span::styled(
            format!("  {footer}"),
            Style::default().fg(theme::get_success()).bg(row_bg),
        ));
    }
    OptionRow { line: Line::from(spans), background: row_bg }
}

fn build_arrow_span(is_selected: bool, is_current: bool, row_bg: Color) -> Span<'static> {
    if is_selected {
        Span::styled(" ▶ ", Style::default().fg(theme::get_accent()).bg(row_bg))
    } else if is_current {
        Span::styled(" • ", Style::default().fg(theme::get_primary()).bg(row_bg))
    } else {
        Span::styled("   ", Style::default().bg(row_bg))
    }
}

fn build_title_style(is_disabled: bool, is_selected: bool, row_bg: Color) -> Style {
    if is_disabled {
        Style::default()
            .fg(theme::get_text_muted())
            .bg(row_bg)
            .add_modifier(Modifier::DIM)
    } else if is_selected {
        Style::default()
            .fg(theme::get_text())
            .bg(row_bg)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::get_text()).bg(row_bg)
    }
}

fn render_option_row(row: OptionRow, row_area: Rect, buf: &mut Buffer) {
    let line_width = row.line.width() as u16;
    for x in row_area.x..row_area.x + row_area.width {
        buf[(x, row_area.y)].set_style(Style::default().bg(row.background));
    }
    let row_rect = Rect {
        x: row_area.x,
        y: row_area.y,
        width: line_width.min(row_area.width),
        height: 1,
    };
    Paragraph::new(row.line).render(row_rect, buf);
}
