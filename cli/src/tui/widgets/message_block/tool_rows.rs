use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
};
use unicode_width::UnicodeWidthStr;

use crate::tui::state::{DiffLineKind, DisplayToolUse, ToolUseStatus};
use crate::tui::theme;

use super::card::{CardRow, build_card, compute_card_text_width};
use super::tool_blocks::build_detail_rows;
use super::Row;

struct ToolLabel {
    icon: &'static str,
    title: String,
    subtitle: String,
}

pub(super) fn render_tool_row(tool: &DisplayToolUse, width: usize, spin: char, details: bool) -> Row {
    let label = build_tool_label(tool);
    let text_width = compute_card_text_width(width);
    let status = build_status_spans(tool, spin);
    let status_width: usize = status.iter().map(|span| span.content.width()).sum();
    let title_width = text_width.saturating_sub(status_width + 4);
    let mut rows = vec![
        CardRow {
            left: vec![
                Span::styled(format!("{}  ", label.icon), Style::default().fg(compute_bar_color(tool))),
                Span::styled(truncate_text(&label.title, title_width), Style::default().fg(theme::get_text())),
            ],
            right: status,
            fill: None,
        },
        CardRow::from_left(vec![Span::styled(format!("   {}", label.subtitle), Style::default().fg(theme::get_text_muted()))]),
    ];
    rows.extend(build_detail_rows(tool, text_width, details));
    Row::Block(build_card(rows, width, compute_bar_color(tool)))
}

fn compute_bar_color(tool: &DisplayToolUse) -> Color {
    match tool.status {
        ToolUseStatus::Error => theme::get_error(),
        ToolUseStatus::Running => theme::get_primary(),
        ToolUseStatus::Completed if is_edit_tool(tool) => theme::get_primary(),
        ToolUseStatus::Completed => theme::get_border(),
    }
}

fn is_edit_tool(tool: &DisplayToolUse) -> bool {
    matches!(tool.name.as_str(), "file_edit" | "file_write")
}

fn build_status_spans(tool: &DisplayToolUse, spin: char) -> Vec<Span<'static>> {
    match tool.status {
        ToolUseStatus::Running => vec![Span::styled(spin.to_string(), Style::default().fg(theme::get_primary()))],
        ToolUseStatus::Error => vec![Span::styled("✗", Style::default().fg(theme::get_error()))],
        ToolUseStatus::Completed if is_edit_tool(tool) => build_change_spans(tool),
        ToolUseStatus::Completed => vec![Span::styled("✓", Style::default().fg(theme::get_success()))],
    }
}

fn build_change_spans(tool: &DisplayToolUse) -> Vec<Span<'static>> {
    let added = tool.diff.iter().filter(|line| line.kind == DiffLineKind::Added).count();
    let removed = tool.diff.iter().filter(|line| line.kind == DiffLineKind::Removed).count();
    let badge = if tool.name == "file_write" { " A " } else { " M " };
    let primary = theme::get_primary();
    vec![
        Span::styled(format!("+{added}"), Style::default().fg(theme::get_success())),
        Span::styled(format!(" −{removed}  "), Style::default().fg(theme::get_error())),
        Span::styled(badge, Style::default().fg(theme::compute_contrast_text(primary)).bg(primary).add_modifier(Modifier::BOLD)),
    ]
}

fn build_tool_label(tool: &DisplayToolUse) -> ToolLabel {
    let summary = tool.input_summary.trim();
    let title = summary.strip_prefix("$ ").unwrap_or(summary);
    let title = if title.is_empty() { tool.name.replace('_', " ") } else { title.to_string() };
    let icon = match tool.name.as_str() {
        "bash" => "$",
        "read" => "≡",
        "grep" | "glob" | "web_search" => "⌕",
        "web_fetch" => "↓",
        "file_edit" => "✎",
        "file_write" => "+",
        "todo_write" | "todo_read" => "☐",
        "ask_user_question" => "?",
        name if name == "agent" || name == "explore" || name.starts_with("delegate_to_") => "◆",
        _ => "⚙",
    };
    ToolLabel { icon, title, subtitle: tool.name.clone() }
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
