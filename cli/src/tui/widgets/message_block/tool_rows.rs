use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::tui::state::{DiffLineKind, DisplayToolUse, ToolUseStatus};
use crate::tui::theme;

use super::tool_blocks::build_detail_lines;
use super::{INDENT, Row};

const RIGHT_MARGIN: usize = 2;

struct ToolLabel {
    title: String,
    name: String,
}

pub(super) fn render_tool_row(tool: &DisplayToolUse, width: usize, spin: char, details: bool) -> Row {
    let mut lines = vec![build_header_line(tool, width, spin)];
    let body = build_detail_lines(tool, width, details);
    if body.is_empty() {
        return Row::Inline(lines);
    }
    lines.extend(body);
    Row::Block(lines)
}

fn build_header_line(tool: &DisplayToolUse, width: usize, spin: char) -> Line<'static> {
    let label = build_tool_label(tool);
    let (glyph, glyph_color) = match tool.status {
        ToolUseStatus::Running => (spin.to_string(), theme::get_primary()),
        ToolUseStatus::Error => ("✗".to_string(), theme::get_error()),
        ToolUseStatus::Completed => ("✓".to_string(), theme::get_success()),
    };
    let changes = if tool.status == ToolUseStatus::Completed && is_edit_tool(tool) { build_change_spans(tool) } else { Vec::new() };
    let changes_width: usize = changes.iter().map(|span| span.content.width()).sum();
    let lead = format!("{INDENT}{glyph} ");
    let name = format!("  {}", label.name);
    let fixed = lead.width() + name.width() + changes_width + RIGHT_MARGIN;
    let title = truncate_text(&label.title, width.saturating_sub(fixed).max(8));
    let mut spans = vec![
        Span::styled(lead, Style::default().fg(glyph_color)),
        Span::styled(title, Style::default().fg(theme::get_text())),
        Span::styled(name, Style::default().fg(theme::get_text_muted())),
    ];
    spans.extend(changes);
    Line::from(spans)
}

fn is_edit_tool(tool: &DisplayToolUse) -> bool {
    matches!(tool.name.as_str(), "file_edit" | "file_write")
}

fn build_change_spans(tool: &DisplayToolUse) -> Vec<Span<'static>> {
    let added = tool.diff.iter().filter(|line| line.kind == DiffLineKind::Added).count();
    let removed = tool.diff.iter().filter(|line| line.kind == DiffLineKind::Removed).count();
    let badge = if tool.name == "file_write" { " A " } else { " M " };
    let primary = theme::get_primary();
    vec![
        Span::styled(format!("  +{added}"), Style::default().fg(theme::get_success())),
        Span::styled(format!(" −{removed}  "), Style::default().fg(theme::get_error())),
        Span::styled(badge, Style::default().fg(theme::compute_contrast_text(primary)).bg(primary).add_modifier(Modifier::BOLD)),
    ]
}

fn build_tool_label(tool: &DisplayToolUse) -> ToolLabel {
    let summary = tool.input_summary.trim();
    let title = summary.strip_prefix("$ ").unwrap_or(summary);
    let title = if title.is_empty() { tool.name.replace('_', " ") } else { title.to_string() };
    ToolLabel { title, name: tool.name.clone() }
}

pub(super) fn truncate_text(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_string();
    }
    let mut out = String::new();
    for c in text.chars() {
        if out.width() + 2 > width {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}
