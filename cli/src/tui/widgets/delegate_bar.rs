use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};

use crate::tui::state::SubAgentState;
use crate::tui::theme;
use crate::tui::widgets::spinner::FRAMES;

pub struct DelegateBar<'a> {
    pub agents: &'a [SubAgentState],
    pub spinner_frame: usize,
}

impl<'a> DelegateBar<'a> {
    pub fn new(agents: &'a [SubAgentState], spinner_frame: usize) -> Self {
        Self { agents, spinner_frame }
    }

    pub fn count_lines(agents: &[SubAgentState]) -> usize {
        agents.iter().map(|a| a.display_lines()).sum()
    }
}

const ROW_PAD: &str = " ";

fn build_heading_line(agent: &SubAgentState, spinner: char) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("{ROW_PAD}{spinner} "),
            Style::default().fg(theme::get_iris()).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            agent.label.clone(),
            Style::default().fg(theme::get_foam()).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ", Style::default()),
        Span::styled(
            format!("step {} · {}", agent.step, &agent.current),
            Style::default().fg(theme::get_subtle()),
        ),
    ])
}

fn build_step_line(entry: &str, position: usize, area_width: u16) -> Line<'static> {
    let dim = if position >= 2 { Modifier::DIM } else { Modifier::empty() };
    Line::from(vec![
        Span::raw(format!("{ROW_PAD}  ")),
        Span::styled(
            "↪ ",
            Style::default().fg(theme::get_text_muted()).add_modifier(dim),
        ),
        Span::styled(
            truncate(entry, area_width.saturating_sub(8) as usize),
            Style::default().fg(theme::get_subtle()).add_modifier(Modifier::ITALIC | dim),
        ),
    ])
}

impl<'a> Widget for DelegateBar<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if self.agents.is_empty() { return; }
        let spinner = FRAMES.get(self.spinner_frame % FRAMES.len()).copied().unwrap_or('·');
        let max_rows = area.height as usize;
        let mut lines: Vec<Line<'static>> = Vec::new();

        for agent in self.agents {
            if lines.len() >= max_rows { break; }

            lines.push(build_heading_line(agent, spinner));

            let tail: Vec<&String> = agent.queue.iter().rev().skip(1).take(4).collect();
            for (i, entry) in tail.iter().enumerate() {
                if lines.len() >= max_rows { break; }
                lines.push(build_step_line(entry, i, area.width));
            }
        }

        Paragraph::new(lines).render(area, buf);
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}
