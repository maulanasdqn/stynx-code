use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::tui::theme;
use crate::tui::widgets::markdown::{render_md_line_wrapped, is_table_line, render_table_block};

struct MarkdownLines {
    lines: Vec<Line<'static>>,
    in_code: bool,
    in_mermaid: bool,
}

impl MarkdownLines {
    fn is_mermaid_line(&self, trimmed_start: &str) -> bool {
        trimmed_start.starts_with("```mermaid") || self.in_mermaid
    }

    fn push_mermaid_line(&mut self, raw: &str) {
        let trimmed_start = raw.trim_start();
        if trimmed_start.starts_with("```mermaid") {
            self.in_mermaid = true; self.in_code = true;
            self.lines.push(Line::from(Span::styled("  ╭─ mermaid ", Style::default().fg(theme::get_iris()).add_modifier(Modifier::BOLD))));
        } else if trimmed_start.starts_with("```") {
            self.in_mermaid = false; self.in_code = false;
            self.lines.push(Line::from(Span::styled("  ╰────────── ", Style::default().fg(theme::get_iris()))));
        } else {
            self.lines.push(Line::from(vec![
                Span::styled("  │ ", Style::default().fg(theme::get_iris())),
                Span::styled(raw.trim_end().to_string(), Style::default().fg(theme::get_gold())),
            ]));
        }
    }

    fn push_code_fence(&mut self, trimmed_start: &str) {
        if self.in_code {
            self.in_code = false;
            self.lines.push(Line::from(Span::styled("  ╰──", Style::default().fg(theme::get_overlay()))));
        } else {
            self.in_code = true;
            let lang = trimmed_start.trim_start_matches('`').trim();
            let label = if lang.is_empty() { "  ╭─ code".to_string() } else { format!("  ╭─ {lang}") };
            self.lines.push(Line::from(Span::styled(label, Style::default().fg(theme::get_overlay()).add_modifier(Modifier::DIM))));
        }
    }

    fn into_indented_lines(mut self) -> Vec<Line<'static>> {
        for line in &mut self.lines {
            line.spans.insert(0, Span::raw(" "));
        }
        self.lines
    }
}

pub(super) fn render_markdown(text: &str, width: usize) -> Vec<Line<'static>> {
    let mut markdown = MarkdownLines { lines: Vec::new(), in_code: false, in_mermaid: false };
    let content_lines: Vec<&str> = text.lines().collect();
    let width = width.saturating_sub(1);
    let mut is_previous_blank = true;
    let mut i = 0;
    while i < content_lines.len() {
        let raw = content_lines[i];
        let trimmed_start = raw.trim_start();
        if raw.trim().is_empty() {
            if !is_previous_blank { markdown.lines.push(Line::from("")); }
            is_previous_blank = true;
            i += 1;
            continue;
        }
        is_previous_blank = false;

        if markdown.is_mermaid_line(trimmed_start) {
            markdown.push_mermaid_line(raw);
        } else if trimmed_start.starts_with("```") {
            markdown.push_code_fence(trimmed_start);
        } else if !markdown.in_code && is_table_line(raw) {
            let start = i;
            while i < content_lines.len() && is_table_line(content_lines[i]) {
                i += 1;
            }
            markdown.lines.extend(render_table_block(&content_lines[start..i], width));
            continue;
        } else {
            markdown.lines.extend(render_md_line_wrapped(raw, markdown.in_code, width));
        }
        i += 1;
    }
    markdown.into_indented_lines()
}
