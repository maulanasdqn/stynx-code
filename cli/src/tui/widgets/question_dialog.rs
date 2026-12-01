use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Widget, Wrap},
};

use crate::tui::state::QaState;
use crate::tui::theme;
use crate::tui::widgets::toast::wrap_plain;

pub struct QuestionDialog<'a> {
    pub qa: &'a QaState,
}

fn format_pick_mark(is_multi_select: bool, is_picked: bool) -> &'static str {
    match (is_multi_select, is_picked) {
        (true, true) => "[x] ",
        (true, false) => "[ ] ",
        (false, true) => "● ",
        (false, false) => "○ ",
    }
}

fn build_label_style(is_focused: bool, is_picked: bool) -> Style {
    let panel = theme::get_background_panel();
    if is_focused {
        Style::default().fg(theme::get_primary()).bg(panel).add_modifier(Modifier::BOLD)
    } else if is_picked {
        Style::default().fg(theme::get_text()).bg(panel).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::get_text()).bg(panel)
    }
}

fn build_dim_style() -> Style {
    Style::default().fg(theme::get_text_muted()).bg(theme::get_background_panel())
}

impl<'a> QuestionDialog<'a> {
    fn render_lines(&self, width: usize) -> Vec<Line<'static>> {
        let mut lines = vec![Line::from("")];
        lines.extend(self.build_tab_lines());
        lines.extend(self.build_question_lines(width));
        lines.extend(self.build_option_lines(width));
        lines.push(Line::from(""));
        lines.push(self.build_hint_line());
        lines
    }

    fn build_tab_lines(&self) -> Vec<Line<'static>> {
        let qa = self.qa;
        if qa.questions.len() <= 1 {
            return Vec::new();
        }
        let panel = theme::get_background_panel();
        let dim = build_dim_style();
        let mut tabs = vec![Span::styled("  ", dim)];
        for (i, question) in qa.questions.iter().enumerate() {
            let mark = if qa.is_answered(i) { "✓ " } else { "" };
            let style = if i == qa.index {
                Style::default().fg(theme::get_background()).bg(theme::get_primary()).add_modifier(Modifier::BOLD)
            } else if qa.is_answered(i) {
                Style::default().fg(theme::get_success()).bg(panel)
            } else {
                dim
            };
            tabs.push(Span::styled(format!(" {mark}{} ", question.header), style));
            tabs.push(Span::styled(" ", dim));
        }
        vec![Line::from(tabs), Line::from("")]
    }

    fn build_question_lines(&self, width: usize) -> Vec<Line<'static>> {
        let question = self.qa.current();
        let title = Style::default().fg(theme::get_text()).bg(theme::get_background_panel()).add_modifier(Modifier::BOLD);
        let mut lines = Vec::new();
        for row in wrap_plain(&question.question, width.saturating_sub(4).max(10)) {
            lines.push(Line::from(Span::styled(format!("  {row}"), title)));
        }
        if question.multi_select {
            lines.push(Line::from(Span::styled("  Select all that apply", build_dim_style())));
        }
        lines.push(Line::from(""));
        lines
    }

    fn build_option_lines(&self, width: usize) -> Vec<Line<'static>> {
        let dim = build_dim_style();
        let rows = self.qa.current().options.iter().map(|o| (o.label.clone(), o.description.clone())).chain(std::iter::once((
            "Other".to_string(),
            None,
        )));
        let mut lines = Vec::new();
        for (i, (label, description)) in rows.enumerate() {
            lines.push(self.build_option_line(i, label));
            if let Some(description) = description {
                for row in wrap_plain(&description, width.saturating_sub(13).max(10)) {
                    lines.push(Line::from(Span::styled(format!("           {row}"), dim)));
                }
            }
        }
        lines
    }

    fn build_option_line(&self, index: usize, label: String) -> Line<'static> {
        let qa = self.qa;
        let question = qa.current();
        let panel = theme::get_background_panel();
        let dim = build_dim_style();
        let focused = index == qa.cursor;
        let picked = qa.picks[qa.index].contains(&index);
        let pointer = if focused { "› " } else { "  " };
        let number = if index < question.options.len() { format!("{}. ", index + 1) } else { "   ".to_string() };
        let mark_style = if picked { Style::default().fg(theme::get_primary()).bg(panel) } else { dim };
        let mut spans = vec![
            Span::styled(format!("  {pointer}"), Style::default().fg(theme::get_primary()).bg(panel)),
            Span::styled(format_pick_mark(question.multi_select, picked), mark_style),
            Span::styled(number, dim),
            Span::styled(label, build_label_style(focused, picked)),
        ];
        if index == question.options.len() && (focused || picked) {
            spans.extend(self.build_other_spans(focused));
        }
        Line::from(spans)
    }

    fn build_other_spans(&self, is_focused: bool) -> Vec<Span<'static>> {
        let panel = theme::get_background_panel();
        let mut spans = vec![
            Span::styled(": ", build_dim_style()),
            Span::styled(self.qa.other[self.qa.index].clone(), Style::default().fg(theme::get_text()).bg(panel)),
        ];
        if is_focused {
            spans.push(Span::styled("▏", Style::default().fg(theme::get_primary()).bg(panel)));
        }
        spans
    }

    fn build_hint_line(&self) -> Line<'static> {
        let dim = build_dim_style();
        let key = Style::default().fg(theme::get_text()).bg(theme::get_background_panel());
        let mut hints = vec![
            Span::styled("  ↑↓ ", key),
            Span::styled("move  ", dim),
            Span::styled("enter ", key),
            Span::styled("confirm  ", dim),
        ];
        if self.qa.current().multi_select {
            hints.push(Span::styled("space ", key));
            hints.push(Span::styled("toggle  ", dim));
        }
        if self.qa.questions.len() > 1 {
            hints.push(Span::styled("←→ ", key));
            hints.push(Span::styled("question  ", dim));
        }
        hints.push(Span::styled("esc ", key));
        hints.push(Span::styled("cancel", dim));
        Line::from(hints)
    }
}

impl<'a> Widget for QuestionDialog<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let width = 76.min(area.width.saturating_sub(4));
        let inner_width = width.saturating_sub(2);
        let lines = self.render_lines(inner_width as usize);
        let content_height = Paragraph::new(lines.clone()).wrap(Wrap { trim: false }).line_count(inner_width) as u16;
        let height = (content_height + 3).min(area.height.saturating_sub(2));
        let x = area.x + area.width.saturating_sub(width) / 2;
        let y = area.y + area.height.saturating_sub(height) / 2;
        let rect = Rect { x, y, width, height };
        Clear.render(rect, buf);

        let header = &self.qa.current().header;
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme::get_border_active()))
            .style(Style::default().bg(theme::get_background_panel()))
            .title(Span::styled(
                format!(" {header} "),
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
