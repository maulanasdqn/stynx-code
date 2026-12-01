use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::tui::state::{DiffLineKind, DisplayToolUse, ToolUseStatus};
use crate::tui::theme;

use super::tool_rows::truncate_text;
use super::{BASH_LINES, DIFF_LINES};

pub(super) fn render_bash_block(tool: &DisplayToolUse, width: usize, spin: char) -> Vec<Line<'static>> {
    let raised = theme::get_background_panel();
    let command = tool.input_summary.strip_prefix("$ ").unwrap_or(&tool.input_summary);
    let lead = if tool.status == ToolUseStatus::Running { format!("{spin} ") } else { "$ ".to_string() };
    let mut body = vec![vec![
        Span::styled(lead, Style::default().fg(theme::get_text_muted()).bg(raised)),
        Span::styled(truncate_text(command, width.saturating_sub(7)), Style::default().fg(theme::get_text()).bg(raised)),
    ]];

    let output: Vec<&String> = tool.output_excerpt.iter().filter(|l| !l.trim().is_empty()).collect();
    if !output.is_empty() {
        body.push(Vec::new());
        let skipped = output.len().saturating_sub(BASH_LINES);
        if skipped > 0 {
            body.push(vec![Span::styled(format!("({skipped} earlier lines)"), Style::default().fg(theme::get_text_muted()).bg(raised))]);
        }
        for line in output.into_iter().skip(skipped) {
            body.push(vec![Span::styled(truncate_text(line, width.saturating_sub(5)), Style::default().fg(theme::get_text_muted()).bg(raised))]);
        }
    }
    render_raised_block(body, width)
}

pub(super) fn render_edit_block(tool: &DisplayToolUse, width: usize) -> Vec<Line<'static>> {
    let raised = theme::get_background_panel();
    let verb = if tool.name == "file_write" { "← Write" } else { "← Edit" };
    let mut body = vec![
        vec![Span::styled(
            truncate_text(&format!("{verb} {}", tool.input_summary.trim()), width.saturating_sub(5)),
            Style::default().fg(theme::get_text_muted()).bg(raised),
        )],
        Vec::new(),
    ];

    let added_bg = theme::blend(theme::get_success(), raised, 0.16);
    let removed_bg = theme::blend(theme::get_error(), raised, 0.16);
    let code_w = width.saturating_sub(8);
    for line in tool.diff.iter().take(DIFF_LINES) {
        let (sign, sign_color, bg, fg) = match line.kind {
            DiffLineKind::Added => ("+", theme::get_success(), added_bg, theme::get_text()),
            DiffLineKind::Removed => ("-", theme::get_error(), removed_bg, theme::get_text()),
            DiffLineKind::Context => (" ", theme::get_text_muted(), raised, theme::get_text_muted()),
        };
        let code = truncate_text(&line.text.replace('\t', "    "), code_w);
        let fill = code_w.saturating_sub(code.width());
        body.push(vec![
            Span::styled(format!(" {sign} "), Style::default().fg(sign_color).bg(bg)),
            Span::styled(code, Style::default().fg(fg).bg(bg)),
            Span::styled(" ".repeat(fill), Style::default().bg(bg)),
        ]);
    }
    if tool.diff.len() > DIFF_LINES {
        body.push(vec![Span::styled(
            format!("({} more lines)", tool.diff.len() - DIFF_LINES),
            Style::default().fg(theme::get_text_muted()).bg(raised),
        )]);
    }
    render_raised_block(body, width)
}

fn render_raised_block(body: Vec<Vec<Span<'static>>>, width: usize) -> Vec<Line<'static>> {
    let raised = theme::get_background_panel();
    let notch = Style::default().fg(theme::get_background()).bg(raised);
    let mut lines = vec![build_padded_line(vec![Span::styled("┃", notch)], width, raised)];
    for row in body {
        let mut spans = vec![Span::styled("┃  ", notch)];
        spans.extend(row);
        lines.push(build_padded_line(spans, width, raised));
    }
    lines.push(build_padded_line(vec![Span::styled("┃", notch)], width, raised));
    lines
}

pub(super) fn build_padded_line(mut spans: Vec<Span<'static>>, width: usize, bg: Color) -> Line<'static> {
    let used: usize = spans.iter().map(|s| s.content.width()).sum();
    if used < width {
        spans.push(Span::styled(" ".repeat(width - used), Style::default().bg(bg)));
    }
    Line::from(spans)
}
