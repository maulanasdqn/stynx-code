use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::tui::theme;

const HINTS: &[(&str, &str)] = &[
    ("^P", "palette"),
    ("^S", "sessions"),
    ("^M", "model"),
    ("/help", "help"),
];

fn build_hint_line() -> Line<'static> {
    let mut spans = Vec::new();
    for (index, (key, label)) in HINTS.iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled("   ", Style::default()));
        }
        spans.push(Span::styled(*key, Style::default().fg(theme::get_text())));
        spans.push(Span::styled(format!(" {label}"), Style::default().fg(theme::get_text_muted())));
    }
    Line::from(spans)
}

pub(super) fn build_empty_lines() -> Vec<Line<'static>> {
    let muted = Style::default().fg(theme::get_text_muted());
    vec![
        Line::from(Span::styled("✦", Style::default().fg(theme::get_primary()).add_modifier(Modifier::BOLD))),
        Line::from(""),
        Line::from(Span::styled("What are we building?", Style::default().fg(theme::get_text()).add_modifier(Modifier::BOLD))),
        Line::from(""),
        Line::from(Span::styled("Ask Stynx to read, change, or explain code in this workspace.", muted)),
        Line::from(""),
        Line::from(""),
        build_hint_line(),
    ]
}
