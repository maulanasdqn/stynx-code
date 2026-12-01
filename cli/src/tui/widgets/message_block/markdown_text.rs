use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::tui::theme;
use crate::tui::widgets::markdown::{render_md_line_wrapped, is_table_line, render_table_block};

use super::card::Surface;
use super::tool_rows::truncate_text;

const CODE_INDENT: usize = 2;

struct MarkdownLines {
    lines: Vec<Line<'static>>,
    is_card: Vec<bool>,
    code_language: Option<String>,
    width: usize,
}

impl MarkdownLines {
    fn push_text(&mut self, lines: Vec<Line<'static>>) {
        self.is_card.extend(lines.iter().map(|_| false));
        self.lines.extend(lines);
    }

    fn build_code_surface(&self) -> Surface {
        Surface { indent: CODE_INDENT, width: self.width.saturating_sub(CODE_INDENT + 1), fill: theme::get_background_panel() }
    }

    fn push_surface_line(&mut self, line: Line<'static>) {
        self.lines.push(line);
        self.is_card.push(true);
    }

    fn push_code_fence(&mut self, trimmed_start: &str) {
        let surface = self.build_code_surface();
        if self.code_language.take().is_some() {
            self.push_surface_line(surface.build_bottom_edge());
            return;
        }
        let language = trimmed_start.trim_start_matches('`').trim();
        let label = if language.is_empty() { "code" } else { language };
        self.code_language = Some(label.to_string());
        let style = Style::default().fg(theme::get_text_muted()).add_modifier(Modifier::BOLD);
        self.push_surface_line(surface.build_top_edge());
        self.push_surface_line(surface.build_line(vec![Span::styled(label.to_string(), style)]));
    }

    fn push_code_line(&mut self, raw: &str) {
        let surface = self.build_code_surface();
        let is_mermaid = self.code_language.as_deref() == Some("mermaid");
        let color = if is_mermaid { theme::get_gold() } else { theme::get_text() };
        let code = truncate_text(&raw.trim_end().replace('\t', "    "), surface.text_width());
        self.push_surface_line(surface.build_line(vec![Span::styled(code, Style::default().fg(color))]));
    }

    fn push_blank(&mut self) {
        self.lines.push(Line::from(""));
        self.is_card.push(true);
    }

    fn into_indented_lines(mut self) -> Vec<Line<'static>> {
        for (line, is_card) in self.lines.iter_mut().zip(self.is_card) {
            if !is_card {
                line.spans.insert(0, Span::raw(" "));
            }
        }
        self.lines
    }
}

pub(super) fn render_markdown(text: &str, width: usize) -> Vec<Line<'static>> {
    let mut markdown = MarkdownLines { lines: Vec::new(), is_card: Vec::new(), code_language: None, width };
    let content_lines: Vec<&str> = text.lines().collect();
    let text_width = width.saturating_sub(1);
    let mut is_previous_blank = true;
    let mut i = 0;
    while i < content_lines.len() {
        let raw = content_lines[i];
        let trimmed_start = raw.trim_start();
        if raw.trim().is_empty() && markdown.code_language.is_none() {
            if !is_previous_blank { markdown.push_blank(); }
            is_previous_blank = true;
            i += 1;
            continue;
        }
        is_previous_blank = false;
        if trimmed_start.starts_with("```") {
            markdown.push_code_fence(trimmed_start);
        } else if markdown.code_language.is_some() {
            markdown.push_code_line(raw);
        } else if is_table_line(raw) {
            let start = i;
            while i < content_lines.len() && is_table_line(content_lines[i]) {
                i += 1;
            }
            markdown.push_text(render_table_block(&content_lines[start..i], text_width));
            continue;
        } else {
            markdown.push_text(render_md_line_wrapped(raw, false, text_width));
        }
        i += 1;
    }
    markdown.into_indented_lines()
}
