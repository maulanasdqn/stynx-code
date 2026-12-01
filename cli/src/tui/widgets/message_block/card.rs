use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

pub(super) const CARD_MARGIN: usize = 1;
const SURFACE_PADDING: usize = 2;

pub(super) struct Surface {
    pub(super) indent: usize,
    pub(super) width: usize,
    pub(super) fill: Color,
}

impl Surface {
    pub(super) fn text_width(&self) -> usize {
        self.width.saturating_sub(SURFACE_PADDING * 2).max(1)
    }

    fn build_edge(&self, corners: (&str, &str), middle: &str) -> Line<'static> {
        let inner = self.width.saturating_sub(2);
        Line::from(vec![
            Span::raw(" ".repeat(self.indent)),
            Span::styled(format!("{}{}{}", corners.0, middle.repeat(inner), corners.1), Style::default().fg(self.fill)),
        ])
    }

    pub(super) fn build_top_edge(&self) -> Line<'static> {
        self.build_edge(("▗", "▖"), "▄")
    }

    pub(super) fn build_bottom_edge(&self) -> Line<'static> {
        self.build_edge(("▝", "▘"), "▀")
    }

    pub(super) fn build_line(&self, spans: Vec<Span<'static>>) -> Line<'static> {
        let used: usize = spans.iter().map(|span| span.content.width()).sum();
        let fill = Style::default().bg(self.fill);
        let mut line = vec![Span::raw(" ".repeat(self.indent)), Span::styled(" ".repeat(SURFACE_PADDING), fill)];
        line.extend(spans.into_iter().map(|span| {
            let style = if span.style.bg.is_some() { span.style } else { span.style.bg(self.fill) };
            Span::styled(span.content, style)
        }));
        let pad = self.width.saturating_sub(used + SURFACE_PADDING);
        line.push(Span::styled(" ".repeat(pad), fill));
        Line::from(line)
    }
}
