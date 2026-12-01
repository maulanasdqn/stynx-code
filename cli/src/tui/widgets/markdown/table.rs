use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::tui::theme;

use super::parse_inline;
use super::wrap::wrap_spans;

pub(super) fn is_table_row(s: &str) -> bool {
    let t = s.trim();
    t.starts_with('|') && t.ends_with('|')
}

pub(super) fn is_table_sep(s: &str) -> bool {
    let t = s.trim();
    is_table_row(t) && t.chars().all(|c| c == '|' || c == '-' || c == ':' || c == ' ')
}

pub(super) fn render_table_row(raw: &str) -> Line<'static> {
    let cells: Vec<&str> = raw.trim().trim_matches('|').split('|').collect();
    let mut spans = vec![Span::styled("  ", Style::default())];
    for (i, cell) in cells.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" │ ", Style::default().fg(theme::get_overlay())));
        }
        let trimmed = cell.trim().to_string();
        spans.push(Span::styled(trimmed, Style::default().fg(theme::get_text())));
    }
    Line::from(spans)
}

pub(crate) fn is_table_line(s: &str) -> bool {
    is_table_row(s)
}

fn compute_cell_width(cell: &str) -> usize {
    parse_inline(cell).iter().map(|s| s.content.chars().count()).sum()
}

pub(crate) fn render_table_block(rows: &[&str], avail_width: usize) -> Vec<Line<'static>> {
    let parsed: Vec<(bool, Vec<String>)> = rows
        .iter()
        .map(|r| {
            let sep = is_table_sep(r);
            let cells = r
                .trim()
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect::<Vec<_>>();
            (sep, cells)
        })
        .collect();

    let ncols = parsed.iter().map(|(_, c)| c.len()).max().unwrap_or(0);
    if ncols == 0 {
        return Vec::new();
    }

    let mut widths = vec![0usize; ncols];
    for (sep, cells) in &parsed {
        if *sep {
            continue;
        }
        for (i, c) in cells.iter().enumerate() {
            widths[i] = widths[i].max(compute_cell_width(c));
        }
    }

    let margin = 2usize;
    let sep_total = 3 * ncols.saturating_sub(1);
    let budget = avail_width
        .saturating_sub(margin + sep_total + 1)
        .max(ncols * 4);
    let min_col = 4usize;
    let mut guard = 0;
    while widths.iter().sum::<usize>() > budget && guard < 100_000 {
        let widest = widths
            .iter()
            .enumerate()
            .filter(|(_, w)| **w > min_col)
            .max_by_key(|(_, w)| **w)
            .map(|(i, _)| i);
        match widest {
            Some(i) => widths[i] -= 1,
            None => break,
        }
        guard += 1;
    }
    let table_w: usize = widths.iter().sum::<usize>() + sep_total;

    let mut out: Vec<Line<'static>> = Vec::new();
    let mut header_done = false;
    for (sep, cells) in &parsed {
        if *sep {
            out.push(Line::from(Span::styled(
                format!("  {}", "─".repeat(table_w)),
                Style::default().fg(theme::get_overlay()).add_modifier(Modifier::DIM),
            )));
            continue;
        }
        let is_header = !header_done;
        header_done = true;

        let wrapped: Vec<Vec<Vec<Span<'static>>>> = (0..ncols)
            .map(|i| {
                let empty = String::new();
                let cell = cells.get(i).unwrap_or(&empty);
                let mut spans = parse_inline(cell);
                if is_header {
                    for s in &mut spans {
                        s.style = s.style.fg(theme::get_rose()).add_modifier(Modifier::BOLD);
                    }
                }
                wrap_spans(&spans, widths[i])
            })
            .collect();

        let row_h = wrapped.iter().map(|c| c.len()).max().unwrap_or(1).max(1);
        for k in 0..row_h {
            let mut spans: Vec<Span<'static>> = vec![Span::styled("  ".to_string(), Style::default())];
            for i in 0..ncols {
                if i > 0 {
                    spans.push(Span::styled(" │ ", Style::default().fg(theme::get_overlay())));
                }
                let seg = wrapped[i].get(k);
                let seg_w: usize = seg
                    .map(|ss| ss.iter().map(|s| s.content.chars().count()).sum())
                    .unwrap_or(0);
                if let Some(ss) = seg {
                    spans.extend(ss.iter().cloned());
                }
                if widths[i] > seg_w {
                    spans.push(Span::styled(" ".repeat(widths[i] - seg_w), Style::default()));
                }
            }
            out.push(Line::from(spans));
        }
    }
    out
}
