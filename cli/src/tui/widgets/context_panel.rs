use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};

use crate::tui::state::AppState;
use crate::tui::theme;
use crate::tui::widgets::surface::paint_soft_surface;

pub const CARD_BORDER_ROWS: usize = 2;
const GAUGE_CELLS: usize = 12;
const LABEL_WIDTH: usize = 9;
const WARNING_PERCENT: f64 = 60.0;
const ERROR_PERCENT: f64 = 85.0;

fn compact_tokens(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1}k", n as f64 / 1_000.0),
        _ => format!("{:.2}M", n as f64 / 1_000_000.0),
    }
}

fn build_panel_title(state: &AppState) -> String {
    if state.sidebar.title.trim().is_empty() {
        state.cwd.trim_end_matches('/').rsplit('/').next().unwrap_or("stynx").to_string()
    } else {
        state.sidebar.title.clone()
    }
}

fn compute_percent_color(percent: f64) -> Color {
    match percent {
        p if p >= ERROR_PERCENT => theme::get_error(),
        p if p >= WARNING_PERCENT => theme::get_warning(),
        _ => theme::get_primary(),
    }
}

fn build_row(label: &str, value: Vec<Span<'static>>) -> Line<'static> {
    let mut spans = vec![Span::styled(format!("{label:<LABEL_WIDTH$}"), Style::default().fg(theme::get_text_muted()))];
    spans.extend(value);
    Line::from(spans)
}

fn build_gauge_line(percent: f64) -> Line<'static> {
    let filled = ((percent / 100.0) * GAUGE_CELLS as f64).round() as usize;
    let filled = filled.min(GAUGE_CELLS);
    build_row("", vec![
        Span::styled("━".repeat(filled), Style::default().fg(compute_percent_color(percent))),
        Span::styled("━".repeat(GAUGE_CELLS - filled), Style::default().fg(theme::get_border())),
    ])
}

pub fn render_panel_lines(state: &AppState) -> Vec<Line<'static>> {
    let used = state.last_input_tokens;
    let window = state.context_window.max(1);
    let percent = (used as f64 / window as f64 * 100.0).min(100.0);
    let text = Style::default().fg(theme::get_text());
    vec![
        Line::from(Span::styled(build_panel_title(state), text.add_modifier(Modifier::BOLD))),
        Line::from(""),
        build_row("Context", vec![
            Span::styled(compact_tokens(used), text),
            Span::styled(format!(" · {percent:.0}%"), Style::default().fg(compute_percent_color(percent))),
        ]),
        build_gauge_line(percent),
        build_row("Window", vec![Span::styled(compact_tokens(window), text)]),
        build_row("Cost", vec![Span::styled(format!("${:.2}", state.total_cost), text)]),
    ]
}

pub struct ContextPanel<'a> {
    pub state: &'a AppState,
}

impl<'a> Widget for ContextPanel<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let inner = paint_soft_surface(area, buf, theme::get_background_panel());
        Paragraph::new(render_panel_lines(self.state)).render(inner, buf);
    }
}
