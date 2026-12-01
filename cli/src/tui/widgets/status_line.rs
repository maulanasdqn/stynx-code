use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Widget,
};

use crate::tui::state::AppState;
use crate::tui::theme;
use crate::tui::widgets::spinner::FRAMES;

const PILL_TINT: f32 = 0.22;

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

fn build_pill(text: String, color: Color) -> Span<'static> {
    let fill = theme::blend(color, theme::get_background(), PILL_TINT);
    Span::styled(format!(" {text} "), Style::default().fg(color).bg(fill))
}

fn build_brand_spans(state: &AppState) -> Vec<Span<'static>> {
    let muted = Style::default().fg(theme::get_text_muted());
    let workspace = state.cwd.rsplit('/').find(|part| !part.is_empty()).unwrap_or("~").to_string();
    let mut spans = vec![
        Span::styled(" ✦ ", Style::default().fg(theme::get_primary())),
        Span::styled("Stynx", Style::default().fg(theme::get_text()).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" · {workspace}"), muted),
    ];
    if let Some(branch) = &state.git_branch {
        spans.push(Span::styled(format!(" · {branch}"), muted));
    }
    spans
}

fn build_mode_pill(state: &AppState) -> Span<'static> {
    let color = match state.permission_mode.as_str() {
        "Plan" => theme::get_warning(),
        "Auto-accept" => theme::get_success(),
        "Bypass" => theme::get_error(),
        _ => theme::get_subtle(),
    };
    let label = if state.permission_mode.is_empty() { "Normal".to_string() } else { state.permission_mode.clone() };
    build_pill(label, color)
}

fn build_activity_pill(state: &AppState) -> Span<'static> {
    let spin = FRAMES[state.spinner_frame % FRAMES.len()];
    if state.is_pending {
        return build_pill(format!("{spin} Connecting"), theme::get_primary());
    }
    if state.is_streaming {
        return build_pill(format!("{spin} Working {}", format_elapsed(state.elapsed_secs)), theme::get_primary());
    }
    build_pill("● Ready".to_string(), theme::get_success())
}

fn build_usage_text(state: &AppState) -> String {
    let percent = state.last_input_tokens as f64 / state.context_window.max(1) as f64 * 100.0;
    format!("{percent:.0}% ctx · ${:.2}", state.total_cost)
}

fn build_right_groups(state: &AppState) -> Vec<Vec<Span<'static>>> {
    let muted = Style::default().fg(theme::get_text_muted());
    vec![
        vec![Span::styled(format!("{}  ", build_usage_text(state)), muted)],
        vec![Span::styled(format!("{}  ", format_model_name(&state.model_name)), muted)],
        vec![build_mode_pill(state), Span::raw(" "), build_activity_pill(state), Span::raw(" ")],
    ]
}

impl<'a> Widget for StatusLine<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.height == 0 {
            return;
        }
        buf.set_style(area, Style::default().bg(theme::get_background()));
        let left = Line::from(build_brand_spans(self.state));
        buf.set_line(area.x, area.y, &left, area.width);
        let mut groups = build_right_groups(self.state);
        while !groups.is_empty() {
            let right = Line::from(groups.concat());
            let right_width = right.width();
            if usize::from(area.width) > left.width() + right_width + 2 {
                let x = area.x + area.width - u16::try_from(right_width).unwrap_or(area.width);
                buf.set_line(x, area.y, &right, area.width);
                return;
            }
            groups.remove(0);
        }
    }
}

fn format_elapsed(secs: u64) -> String {
    if secs >= 60 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}
