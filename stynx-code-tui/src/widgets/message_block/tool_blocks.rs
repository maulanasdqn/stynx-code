use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::state::{DiffLineKind, DisplayToolUse, ToolUseStatus};
use crate::theme;

use super::tool_rows::clip;
use super::{BASH_LINES, DIFF_LINES};

pub(super) fn bash_block(tool: &DisplayToolUse, width: usize, spin: char) -> Vec<Line<'static>> {
    let raised = theme::BACKGROUND_PANEL();
    let command = tool.input_summary.strip_prefix("$ ").unwrap_or(&tool.input_summary);
    let lead = if tool.status == ToolUseStatus::Running { format!("{spin} ") } else { "$ ".to_string() };
    let mut body = vec![vec![
        Span::styled(lead, Style::default().fg(theme::TEXT_MUTED()).bg(raised)),
        Span::styled(clip(command, width.saturating_sub(7)), Style::default().fg(theme::TEXT()).bg(raised)),
    ]];

    let output: Vec<&String> = tool.output_excerpt.iter().filter(|l| !l.trim().is_empty()).collect();
    if !output.is_empty() {
        body.push(Vec::new());
        let skipped = output.len().saturating_sub(BASH_LINES);
        if skipped > 0 {
            body.push(vec![Span::styled(format!("({skipped} earlier lines)"), Style::default().fg(theme::TEXT_MUTED()).bg(raised))]);
        }
        for line in output.into_iter().skip(skipped) {
            body.push(vec![Span::styled(clip(line, width.saturating_sub(5)), Style::default().fg(theme::TEXT_MUTED()).bg(raised))]);
        }
    }
    raised_block(body, width)
}

pub(super) fn edit_block(tool: &DisplayToolUse, width: usize) -> Vec<Line<'static>> {
    let raised = theme::BACKGROUND_PANEL();
    let verb = if tool.name == "file_write" { "← Write" } else { "← Edit" };
    let mut body = vec![
        vec![Span::styled(
            clip(&format!("{verb} {}", tool.input_summary.trim()), width.saturating_sub(5)),
            Style::default().fg(theme::TEXT_MUTED()).bg(raised),
        )],
        Vec::new(),
    ];

    let added_bg = theme::blend(theme::SUCCESS(), raised, 0.16);
    let removed_bg = theme::blend(theme::ERROR(), raised, 0.16);
    let code_w = width.saturating_sub(8);
    for line in tool.diff.iter().take(DIFF_LINES) {
        let (sign, sign_color, bg, fg) = match line.kind {
            DiffLineKind::Added => ("+", theme::SUCCESS(), added_bg, theme::TEXT()),
            DiffLineKind::Removed => ("-", theme::ERROR(), removed_bg, theme::TEXT()),
            DiffLineKind::Context => (" ", theme::TEXT_MUTED(), raised, theme::TEXT_MUTED()),
        };
        let code = clip(&line.text.replace('\t', "    "), code_w);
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
            Style::default().fg(theme::TEXT_MUTED()).bg(raised),
        )]);
    }
    raised_block(body, width)
}

fn raised_block(body: Vec<Vec<Span<'static>>>, width: usize) -> Vec<Line<'static>> {
    let raised = theme::BACKGROUND_PANEL();
    let notch = Style::default().fg(theme::BACKGROUND()).bg(raised);
    let mut lines = vec![padded(vec![Span::styled("┃", notch)], width, raised)];
    for row in body {
        let mut spans = vec![Span::styled("┃  ", notch)];
        spans.extend(row);
        lines.push(padded(spans, width, raised));
    }
    lines.push(padded(vec![Span::styled("┃", notch)], width, raised));
    lines
}

pub(super) fn padded(mut spans: Vec<Span<'static>>, width: usize, bg: Color) -> Line<'static> {
    let used: usize = spans.iter().map(|s| s.content.width()).sum();
    if used < width {
        spans.push(Span::styled(" ".repeat(width - used), Style::default().bg(bg)));
    }
    Line::from(spans)
}
