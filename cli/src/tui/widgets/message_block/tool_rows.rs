use ratatui::{
    style::Style,
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::tui::state::{DisplayToolUse, ToolUseStatus};
use crate::tui::theme;
use crate::tui::widgets::toast::wrap_plain;

use super::tool_blocks::{render_bash_block, render_edit_block};
use super::{INDENT, Row};

pub(super) fn render_tool_row(tool: &DisplayToolUse, width: usize, spin: char, details: bool) -> Row {
    let is_bash = tool.name == "bash";
    let is_edit = matches!(tool.name.as_str(), "file_edit" | "file_write");
    if details && tool.status != ToolUseStatus::Error {
        if is_bash && !tool.input_summary.is_empty() {
            return Row::Block(render_bash_block(tool, width, spin));
        }
        if is_edit && !tool.diff.is_empty() {
            return Row::Block(render_edit_block(tool, width));
        }
    }

    let (glyph, label) = build_tool_label(tool);
    let (icon, icon_style, text_style) = match tool.status {
        ToolUseStatus::Running => (spin.to_string(), Style::default().fg(theme::get_text()), Style::default().fg(theme::get_text_muted())),
        ToolUseStatus::Completed => (glyph.to_string(), Style::default().fg(theme::get_text_muted()), Style::default().fg(theme::get_text_muted())),
        ToolUseStatus::Error => ("✗".to_string(), Style::default().fg(theme::get_error()), Style::default().fg(theme::get_error())),
    };
    let mut lines = vec![Line::from(vec![
        Span::styled(format!("{INDENT}{icon} "), icon_style),
        Span::styled(truncate_text(&label, width.saturating_sub(6)), text_style),
    ])];

    let detail_style = Style::default().fg(theme::get_text_muted());
    if tool.status == ToolUseStatus::Error && !tool.output_preview.trim().is_empty() {
        for row in wrap_plain(tool.output_preview.trim(), width.saturating_sub(7).max(8)).into_iter().take(3) {
            lines.push(Line::from(Span::styled(format!("{INDENT}  {row}"), Style::default().fg(theme::get_error()))));
        }
    }
    for step in tool.sub_progress.iter().rev().take(3).rev() {
        lines.push(Line::from(Span::styled(
            format!("{INDENT}  ↳ {}", truncate_text(step, width.saturating_sub(9))),
            detail_style,
        )));
    }
    Row::Inline(lines)
}

fn build_tool_label(tool: &DisplayToolUse) -> (&'static str, String) {
    let summary = tool.input_summary.trim();
    let with = |name: &str| if summary.is_empty() { name.to_string() } else { format!("{name} {summary}") };
    match tool.name.as_str() {
        "bash" => ("$", summary.strip_prefix("$ ").unwrap_or(summary).to_string()),
        "read" => ("→", with("Read")),
        "grep" => ("✱", with("Grep")),
        "glob" => ("✱", with("Glob")),
        "web_fetch" => ("%", with("WebFetch")),
        "web_search" => ("◈", with("Web Search")),
        "file_edit" => ("←", with("Edit")),
        "file_write" => ("←", with("Write")),
        "todo_write" | "todo_read" => ("⚙", with("Todos")),
        "ask_user_question" => ("?", with("Question")),
        name if name == "agent" || name == "explore" || name.starts_with("delegate_to_") => {
            let who = name.strip_prefix("delegate_to_").unwrap_or(name);
            ("↳", with(&format!("{} Subagent", capitalize(who))))
        }
        other => ("⚙", with(&capitalize(&other.replace('_', " ")))),
    }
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

fn capitalize(text: &str) -> String {
    text.split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map(|first| first.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}
