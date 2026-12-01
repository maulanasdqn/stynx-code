mod card;
mod markdown_text;
mod tool_blocks;
mod tool_rows;
mod user_bubble;

use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::tui::state::{DisplayMessage, MessagePart};
use crate::tui::theme;

use card::{CardRow, build_card, compute_card_text_width};
use markdown_text::render_markdown;
use tool_rows::{truncate_text, render_tool_row};
use user_bubble::render_user_bubble;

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
        "user" => lines.extend(render_user_bubble(&msg.content, width)),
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

fn find_spinner_row(message: &DisplayMessage, spin: char, thinking_active: bool) -> Option<Row> {
    let is_waiting = message.is_streaming && thinking_active && message.content.trim().is_empty() && message.tool_uses.is_empty();
    if !is_waiting {
        return None;
    }
    Some(Row::Inline(vec![Line::from(vec![
        Span::styled(format!("{INDENT}{spin} "), Style::default().fg(theme::get_primary())),
        Span::styled("Thinking", Style::default().fg(theme::get_text_muted())),
    ])]))
}

fn find_thought_row(message: &DisplayMessage, width: usize) -> Option<Row> {
    if message.thinking.trim().is_empty() || message.is_streaming {
        return None;
    }
    let first_line = message.thinking.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    let preview = first_line.trim_start_matches("**").replace("**", "");
    let muted = Style::default().fg(theme::get_text_muted());
    let rows = vec![
        CardRow::from_left(vec![Span::styled("◌  Thinking", muted.add_modifier(Modifier::BOLD))]),
        CardRow::from_left(vec![Span::styled(
            format!("{INDENT}{}", truncate_text(&preview, compute_card_text_width(width).saturating_sub(INDENT.len()))),
            muted.add_modifier(Modifier::ITALIC),
        )]),
    ];
    Some(Row::Block(build_card(rows, width, theme::get_border())))
}

fn build_text_row(text: &str, width: usize) -> Row {
    let mut lines = vec![Line::from(Span::styled(
        format!("{INDENT}STYNX"),
        Style::default().fg(theme::get_text_muted()).add_modifier(Modifier::BOLD),
    ))];
    lines.extend(render_markdown(text, width));
    Row::Text(lines)
}

fn join_rows(rows: Vec<Row>) -> Vec<Line<'static>> {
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
    lines
}

fn push_footer_line(lines: &mut Vec<Line<'static>>, footer: &str) {
    if !lines.is_empty() {
        lines.push(Line::from(""));
    }
    lines.push(Line::from(Span::styled(format!("{INDENT}{footer}"), Style::default().fg(theme::get_text_muted()))));
}

fn render_assistant_rows(msg: &DisplayMessage, width: usize, spin: char, thinking_active: bool, details: bool) -> Vec<Line<'static>> {
    let mut rows: Vec<Row> = Vec::new();

    rows.extend(find_spinner_row(msg, spin, thinking_active));
    rows.extend(find_thought_row(msg, width));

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
            MessagePart::Text(text) if !text.trim().is_empty() => rows.push(build_text_row(text, width)),
            MessagePart::Text(_) => {}
            MessagePart::Tool(index) => {
                if let Some(tool) = msg.tool_uses.get(*index) {
                    rows.push(render_tool_row(tool, width, spin, details));
                }
            }
        }
    }

    let mut lines = join_rows(rows);
    if let Some(footer) = &msg.footer {
        push_footer_line(&mut lines, footer);
    }
    lines
}
