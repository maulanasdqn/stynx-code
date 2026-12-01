use ratatui::{
    style::Style,
    text::Span,
};

use crate::tui::state::{DiffLine, DiffLineKind, DisplayToolUse, ToolUseStatus};
use crate::tui::theme;
use crate::tui::widgets::toast::wrap_plain;

use super::card::CardRow;
use super::tool_rows::truncate_text;
use super::{BASH_LINES, DIFF_LINES};

const ERROR_LINES: usize = 3;
const PROGRESS_LINES: usize = 3;
const BODY_INDENT: &str = "   ";

pub(super) fn build_detail_rows(tool: &DisplayToolUse, text_width: usize, details: bool) -> Vec<CardRow> {
    if tool.status == ToolUseStatus::Error {
        return build_error_rows(tool, text_width);
    }
    let mut rows = build_progress_rows(tool, text_width);
    if !details {
        return rows;
    }
    if tool.name == "bash" {
        rows.extend(build_output_rows(tool, text_width));
    } else if matches!(tool.name.as_str(), "file_edit" | "file_write") {
        rows.extend(build_diff_rows(&tool.diff, text_width));
    }
    rows
}

fn build_muted_row(text: String) -> CardRow {
    CardRow::from_left(vec![Span::styled(text, Style::default().fg(theme::get_text_muted()))])
}

fn build_error_rows(tool: &DisplayToolUse, text_width: usize) -> Vec<CardRow> {
    let style = Style::default().fg(theme::get_error());
    wrap_plain(tool.output_preview.trim(), text_width.saturating_sub(BODY_INDENT.len()).max(8))
        .into_iter()
        .take(ERROR_LINES)
        .map(|row| CardRow::from_left(vec![Span::styled(format!("{BODY_INDENT}{row}"), style)]))
        .collect()
}

fn build_progress_rows(tool: &DisplayToolUse, text_width: usize) -> Vec<CardRow> {
    let skip = tool.sub_progress.len().saturating_sub(PROGRESS_LINES);
    tool.sub_progress
        .iter()
        .skip(skip)
        .map(|step| build_muted_row(format!("{BODY_INDENT}↳ {}", truncate_text(step, text_width.saturating_sub(6)))))
        .collect()
}

fn build_output_rows(tool: &DisplayToolUse, text_width: usize) -> Vec<CardRow> {
    let output: Vec<&String> = tool.output_excerpt.iter().filter(|line| !line.trim().is_empty()).collect();
    if output.is_empty() {
        return Vec::new();
    }
    let mut rows = vec![CardRow::default()];
    let skipped = output.len().saturating_sub(BASH_LINES);
    if skipped > 0 {
        rows.push(build_muted_row(format!("{BODY_INDENT}({skipped} earlier lines)")));
    }
    for line in output.into_iter().skip(skipped) {
        rows.push(build_muted_row(format!("{BODY_INDENT}{}", truncate_text(line, text_width.saturating_sub(4)))));
    }
    rows
}

fn build_diff_row(line: &DiffLine, text_width: usize) -> CardRow {
    let panel = theme::get_background_panel();
    let (sign, sign_color, fill, fg) = match line.kind {
        DiffLineKind::Added => ("+", theme::get_success(), theme::blend(theme::get_success(), panel, 0.16), theme::get_text()),
        DiffLineKind::Removed => ("-", theme::get_error(), theme::blend(theme::get_error(), panel, 0.16), theme::get_text()),
        DiffLineKind::Context => (" ", theme::get_text_muted(), panel, theme::get_text_muted()),
    };
    let code = truncate_text(&line.text.replace('\t', "    "), text_width.saturating_sub(4));
    CardRow {
        left: vec![
            Span::styled(format!(" {sign} "), Style::default().fg(sign_color)),
            Span::styled(code, Style::default().fg(fg)),
        ],
        right: Vec::new(),
        fill: Some(fill),
    }
}

fn build_diff_rows(diff: &[DiffLine], text_width: usize) -> Vec<CardRow> {
    if diff.is_empty() {
        return Vec::new();
    }
    let mut rows = vec![CardRow::default()];
    rows.extend(diff.iter().take(DIFF_LINES).map(|line| build_diff_row(line, text_width)));
    if diff.len() > DIFF_LINES {
        let more = format!("{BODY_INDENT}({} more lines)", diff.len() - DIFF_LINES);
        rows.push(build_muted_row(more));
    }
    rows
}
