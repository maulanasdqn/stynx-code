use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::tui::state::{DiffLine, DiffLineKind, DisplayToolUse, ToolUseStatus};
use crate::tui::theme;
use crate::tui::widgets::toast::wrap_plain;

use super::tool_rows::truncate_text;
use super::{BASH_LINES, DIFF_LINES, INDENT};

const ERROR_LINES: usize = 3;
const PROGRESS_LINES: usize = 3;
const GUIDE: &str = "│ ";
const DIFF_TINT: f32 = 0.16;
const RIGHT_MARGIN: usize = 2;

fn compute_body_width(width: usize) -> usize {
    width.saturating_sub(INDENT.len() + GUIDE.width() + RIGHT_MARGIN).max(8)
}

fn build_body_line(spans: Vec<Span<'static>>, width: usize, fill: Option<Color>) -> Line<'static> {
    let guide = Span::styled(format!("{INDENT}{GUIDE}"), Style::default().fg(theme::get_border()));
    let mut line = vec![guide];
    let used: usize = INDENT.len() + GUIDE.width() + spans.iter().map(|span| span.content.width()).sum::<usize>();
    let Some(fill) = fill else {
        line.extend(spans);
        return Line::from(line);
    };
    line.extend(spans.into_iter().map(|span| {
        let style = span.style.bg(fill);
        Span::styled(span.content, style)
    }));
    line.push(Span::styled(" ".repeat(width.saturating_sub(used + RIGHT_MARGIN)), Style::default().bg(fill)));
    Line::from(line)
}

fn build_muted_line(text: String, width: usize) -> Line<'static> {
    build_body_line(vec![Span::styled(text, Style::default().fg(theme::get_text_muted()))], width, None)
}

pub(super) fn build_detail_lines(tool: &DisplayToolUse, width: usize, details: bool) -> Vec<Line<'static>> {
    if tool.status == ToolUseStatus::Error {
        return build_error_lines(tool, width);
    }
    let mut lines = build_progress_lines(tool, width);
    if !details {
        return lines;
    }
    if tool.name == "bash" {
        lines.extend(build_output_lines(tool, width));
    } else if matches!(tool.name.as_str(), "file_edit" | "file_write") {
        lines.extend(build_diff_lines(&tool.diff, width));
    }
    lines
}

fn build_error_lines(tool: &DisplayToolUse, width: usize) -> Vec<Line<'static>> {
    let style = Style::default().fg(theme::get_error());
    wrap_plain(tool.output_preview.trim(), compute_body_width(width))
        .into_iter()
        .take(ERROR_LINES)
        .map(|row| build_body_line(vec![Span::styled(row, style)], width, None))
        .collect()
}

fn build_progress_lines(tool: &DisplayToolUse, width: usize) -> Vec<Line<'static>> {
    let skip = tool.sub_progress.len().saturating_sub(PROGRESS_LINES);
    tool.sub_progress
        .iter()
        .skip(skip)
        .map(|step| build_muted_line(format!("↳ {}", truncate_text(step, compute_body_width(width).saturating_sub(2))), width))
        .collect()
}

fn build_output_lines(tool: &DisplayToolUse, width: usize) -> Vec<Line<'static>> {
    let output: Vec<&String> = tool.output_excerpt.iter().filter(|line| !line.trim().is_empty()).collect();
    let skipped = output.len().saturating_sub(BASH_LINES);
    let mut lines = Vec::new();
    if skipped > 0 {
        lines.push(build_muted_line(format!("({skipped} earlier lines)"), width));
    }
    for line in output.into_iter().skip(skipped) {
        lines.push(build_muted_line(truncate_text(line, compute_body_width(width)), width));
    }
    lines
}

fn build_diff_line(line: &DiffLine, width: usize) -> Line<'static> {
    let base = theme::get_background();
    let (sign, sign_color, fill, fg) = match line.kind {
        DiffLineKind::Added => ("+", theme::get_success(), Some(theme::blend(theme::get_success(), base, DIFF_TINT)), theme::get_text()),
        DiffLineKind::Removed => ("-", theme::get_error(), Some(theme::blend(theme::get_error(), base, DIFF_TINT)), theme::get_text()),
        DiffLineKind::Context => (" ", theme::get_text_muted(), None, theme::get_text_muted()),
    };
    let code = truncate_text(&line.text.replace('\t', "    "), compute_body_width(width).saturating_sub(2));
    let spans = vec![
        Span::styled(format!("{sign} "), Style::default().fg(sign_color)),
        Span::styled(code, Style::default().fg(fg)),
    ];
    build_body_line(spans, width, fill)
}

fn build_diff_lines(diff: &[DiffLine], width: usize) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = diff.iter().take(DIFF_LINES).map(|line| build_diff_line(line, width)).collect();
    if diff.len() > DIFF_LINES {
        lines.push(build_muted_line(format!("({} more lines)", diff.len() - DIFF_LINES), width));
    }
    lines
}
