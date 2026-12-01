mod markdown_text;
mod tool_blocks;
mod tool_rows;

use ratatui::{
    style::Style,
    text::{Line, Span},
};

use crate::tui::state::{DisplayMessage, MessagePart};
use crate::tui::theme;
use super::toast::wrap_plain;

use markdown_text::render_markdown;
use tool_blocks::build_padded_line;
use tool_rows::{truncate_text, render_tool_row};

const INDENT: &str = "   ";
const BASH_LINES: usize = 10;
const DIFF_LINES: usize = 40;

enum Row {
    Text(Vec<Line<'static>>),
    Inline(Vec<Line<'static>>),
    Block(Vec<Line<'static>>),
}

pub fn render_message(
    msg: &DisplayMessage,
    width: usize,
    spin: char,
    thinking_active: bool,
    details: bool,
) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = Vec::new();
    match msg.role.as_str() {
        "user" => lines.extend(render_user_block(&msg.content, width)),
        "error" => {
            for (i, raw) in msg.content.lines().enumerate() {
                let text = if i == 0 { format!("{INDENT}Error: {}", raw.trim_end()) } else { format!("{INDENT}{}", raw.trim_end()) };
                lines.push(Line::from(Span::styled(text, Style::default().fg(theme::get_error()))));
            }
        }
        "system" => {
            for raw in msg.content.lines() {
                lines.push(Line::from(Span::styled(
                    format!("{INDENT}{}", raw.trim_end()),
                    Style::default().fg(theme::get_text_muted()),
                )));
            }
        }
        _ => lines.extend(render_assistant_rows(msg, width, spin, thinking_active, details)),
    }
    lines.push(Line::from(""));
    lines
}

fn render_assistant_rows(msg: &DisplayMessage, width: usize, spin: char, thinking_active: bool, details: bool) -> Vec<Line<'static>> {
    let mut rows: Vec<Row> = Vec::new();

    if msg.is_streaming && thinking_active && msg.content.trim().is_empty() && msg.tool_uses.is_empty() {
        rows.push(Row::Inline(vec![Line::from(vec![
            Span::styled(format!("{INDENT}{spin} "), Style::default().fg(theme::get_text())),
            Span::styled("Thinking", Style::default().fg(theme::get_text())),
        ])]));
    }
    if !msg.thinking.is_empty() && !msg.is_streaming {
        let count = msg.thinking.lines().filter(|l| !l.trim().is_empty()).count();
        let title = msg.thinking.trim_start().strip_prefix("**")
            .and_then(|rest| rest.split_once("**"))
            .map(|(title, _)| format!(": {}", title.trim()))
            .unwrap_or_default();
        let dim_warning = theme::blend(theme::get_warning(), theme::get_background(), 0.6);
        rows.push(Row::Inline(vec![Line::from(Span::styled(
            truncate_text(&format!("{INDENT}+ Thought{title} · {count} lines"), width),
            Style::default().fg(dim_warning),
        ))]));
    }

    let fallback: Vec<MessagePart>;
    let parts = if msg.parts.is_empty() {
        let mut parts = vec![MessagePart::Text(msg.content.clone())];
        parts.extend((0..msg.tool_uses.len()).map(MessagePart::Tool));
        fallback = parts;
        &fallback
    } else {
        &msg.parts
    };

    for part in parts {
        match part {
            MessagePart::Text(text) if !text.trim().is_empty() => rows.push(Row::Text(render_markdown(text, width))),
            MessagePart::Text(_) => {}
            MessagePart::Tool(index) => {
                if let Some(tool) = msg.tool_uses.get(*index) {
                    rows.push(render_tool_row(tool, width, spin, details));
                }
            }
        }
    }

    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut previous_inline = false;
    for row in rows {
        let (is_inline, row_lines) = match row {
            Row::Inline(l) => (true, l),
            Row::Text(l) | Row::Block(l) => (false, l),
        };
        if !lines.is_empty() && !(is_inline && previous_inline) {
            lines.push(Line::from(""));
        }
        previous_inline = is_inline;
        lines.extend(row_lines);
    }

    if let Some(footer) = &msg.footer {
        if !lines.is_empty() {
            lines.push(Line::from(""));
        }
        lines.push(Line::from(vec![
            Span::styled(format!("{INDENT}Stynx"), Style::default().fg(theme::get_primary())),
            Span::styled(format!(" · {footer}"), Style::default().fg(theme::get_text_muted())),
        ]));
    }
    lines
}

fn render_user_block(content: &str, width: usize) -> Vec<Line<'static>> {
    let raised = theme::get_background_panel();
    let bar = Style::default().fg(theme::get_primary()).bg(raised);
    let text = Style::default().fg(theme::get_text()).bg(raised);
    let text_w = width.saturating_sub(5).max(8);

    let mut lines = vec![build_padded_line(vec![Span::styled("┃", bar)], width, raised)];
    for raw in content.lines() {
        for row in wrap_plain(raw, text_w) {
            lines.push(build_padded_line(vec![Span::styled("┃  ", bar), Span::styled(row, text)], width, raised));
        }
    }
    lines.push(build_padded_line(vec![Span::styled("┃", bar)], width, raised));
    lines
}
