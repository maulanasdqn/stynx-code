use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Widget,
};
use unicode_width::UnicodeWidthStr;

use crate::tui::state::AppState;
use crate::tui::theme;
use crate::tui::widgets::spinner::FRAMES;

pub struct StatusLine<'a> {
    pub state: &'a AppState,
}

pub fn format_model_name(model: &str) -> String {
    let base = model.rsplit('/').next().unwrap_or(model);
    let (base, long_context) = match base.strip_suffix("[1m]") {
        Some(stripped) => (stripped, true),
        None => (base, false),
    };
    let Some(rest) = base.strip_prefix("claude-") else { return base.to_string() };
    let mut parts = rest.split('-').filter(|p| !(p.len() >= 6 && p.chars().all(|c| c.is_ascii_digit())));
    let family = parts.next().unwrap_or(rest);
    let version: Vec<&str> = parts.collect();
    let mut name = family[..1].to_uppercase() + &family[1..];
    if !version.is_empty() {
        name.push(' ');
        name.push_str(&version.join("."));
    }
    if long_context {
        name.push_str(" 1M");
    }
    name
}

fn compact(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1}k", n as f64 / 1_000.0),
        _ => format!("{:.1}M", n as f64 / 1_000_000.0),
    }
}

fn build_left_spans(state: &AppState, dim: Style) -> Vec<Span<'static>> {
    let (mode_label, mode_color) = match state.permission_mode.as_str() {
        "Plan" => ("PLAN", theme::get_warning()),
        "Auto-accept" => ("AUTO", theme::get_success()),
        "Bypass" => ("BYPASS", theme::get_error()),
        _ => ("BUILD", theme::get_primary()),
    };
    let mut left = vec![
        Span::styled(
            format!(" {mode_label} "),
            Style::default().fg(theme::get_background()).bg(mode_color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" {}", format_model_name(&state.model_name)), Style::default().fg(theme::get_text())),
    ];
    let spin = FRAMES[state.spinner_frame % FRAMES.len()];
    if state.is_pending {
        left.push(Span::styled(format!("  {spin} connecting"), dim));
    } else if state.is_streaming {
        left.push(Span::styled(
            format!("  {spin} working {}", format_elapsed(state.elapsed_secs)),
            Style::default().fg(theme::get_primary()),
        ));
    }
    left
}

fn build_right_parts(state: &AppState) -> Vec<String> {
    let percent = state.last_input_tokens as f64 / state.context_window.max(1) as f64 * 100.0;
    let mut right_parts = vec![format_cwd(&state.cwd, 32)];
    if let Some(branch) = &state.git_branch {
        right_parts.push(format!("({branch})"));
    }
    right_parts.push(format!("↑{} ↓{}", compact(state.total_input), compact(state.total_output)));
    right_parts.push(format!("{percent:.0}% ctx"));
    right_parts.push(format!("${:.2}", state.total_cost));
    right_parts
}

impl<'a> Widget for StatusLine<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.height == 0 {
            return;
        }
        let s = self.state;
        buf.set_style(area, Style::default().bg(theme::get_background()));
        let dim = Style::default().fg(theme::get_text_muted());

        let left = build_left_spans(s, dim);
        let mut right_parts = build_right_parts(s);

        let left_line = Line::from(left);
        let left_width = left_line.width();
        buf.set_line(area.x, area.y, &left_line, area.width);
        while !right_parts.is_empty() {
            let right = format!("{} ", right_parts.join("  "));
            let right_width = right.width();
            if usize::from(area.width) > left_width + right_width + 2 {
                let x = area.x + area.width - right_width as u16;
                buf.set_string(x, area.y, &right, dim);
                break;
            }
            right_parts.remove(0);
        }
    }
}

fn format_cwd(cwd: &str, max: usize) -> String {
    let with_tilde = if let Some(home) = std::env::var_os("HOME") {
        if let Some(home) = home.to_str() {
            if cwd.starts_with(home) {
                format!("~{}", &cwd[home.len()..])
            } else {
                cwd.to_string()
            }
        } else {
            cwd.to_string()
        }
    } else {
        cwd.to_string()
    };

    if with_tilde.len() <= max {
        return with_tilde;
    }
    let take = max.saturating_sub(1);
    let start = with_tilde.len().saturating_sub(take);
    format!("…{}", &with_tilde[start..])
}

fn format_elapsed(secs: u64) -> String {
    if secs >= 60 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}
