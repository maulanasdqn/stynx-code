use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::tui::theme;
use super::{HINTS, LOGO_ART, LOGO_SUBTITLE};

fn format_centered(text: &str, width: usize) -> String {
    let char_count = text.chars().count();
    if char_count >= width {
        return text.to_string();
    }
    let extra = width - char_count;
    let left = extra / 2;
    let right = extra - left;
    format!("{}{}{}", " ".repeat(left), text, " ".repeat(right))
}

pub(super) fn build_logo_lines() -> Vec<Line<'static>> {
    let logo_w = LOGO_ART.iter().map(|s| s.chars().count()).max().unwrap_or(0);
    let mut lines: Vec<Line<'static>> = Vec::new();
    for art in LOGO_ART {
        lines.push(Line::from(Span::styled(
            format_centered(art, logo_w),
            Style::default().fg(theme::get_primary()).add_modifier(Modifier::BOLD),
        )));
    }
    lines.push(Line::from(Span::styled(
        format_centered(LOGO_SUBTITLE, logo_w),
        Style::default().fg(theme::get_primary()),
    )));
    lines
}

pub(super) fn build_hint_lines() -> Vec<Line<'static>> {
    let key_w = HINTS.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0);
    let label_w = HINTS.iter().map(|(_, l)| l.chars().count()).max().unwrap_or(0);
    let mut lines: Vec<Line<'static>> = Vec::new();
    for (k, l) in HINTS {
        let key = format!("{:>width$}", k, width = key_w);
        let label = format!("{:<width$}", l, width = label_w);
        lines.push(Line::from(vec![
            Span::styled(key, Style::default().fg(theme::get_primary()).add_modifier(Modifier::BOLD)),
            Span::raw("   "),
            Span::styled(label, Style::default().fg(theme::get_text_muted())),
        ]));
    }
    lines
}
