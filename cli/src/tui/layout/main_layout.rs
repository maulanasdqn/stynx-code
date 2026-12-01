use ratatui::layout::{Constraint, Layout, Rect};

use crate::tui::widgets::context_panel::CARD_BORDER_ROWS;
use crate::tui::widgets::input_box::COMPOSER_CHROME_ROWS;

const THINKING_CHROME_ROWS: usize = 3;

pub struct LayoutResult {
    pub diff: Option<Rect>,
    pub tool_info: Option<Rect>,
    pub messages: Rect,
    pub thinking: Option<Rect>,
    pub delegate: Option<Rect>,
    pub summary: Option<Rect>,
    pub input: Rect,
    pub header: Rect,
}

pub struct MainLayout;

impl MainLayout {
    pub const TOOL_HISTORY_WIDTH: u16 = 40;
    pub const MIN_MAIN_WIDTH: u16 = 60;
    const GUTTER: u16 = 1;
    const HEADER_HEIGHT: u16 = 1;

    fn has_sidebar(area: Rect) -> bool {
        area.width > Self::TOOL_HISTORY_WIDTH + Self::MIN_MAIN_WIDTH
    }

    pub fn compute_input_text_width(area: Rect) -> usize {
        let main = if Self::has_sidebar(area) {
            area.width - Self::TOOL_HISTORY_WIDTH - Self::GUTTER * 2
        } else {
            area.width.saturating_sub(Self::GUTTER * 2)
        };
        usize::from(main.saturating_sub(4)).max(1)
    }

    fn split_columns(area: Rect) -> (Rect, Option<Rect>) {
        if Self::has_sidebar(area) {
            let chunks = Layout::horizontal([
                Constraint::Length(Self::GUTTER),
                Constraint::Min(1),
                Constraint::Length(Self::GUTTER),
                Constraint::Length(Self::TOOL_HISTORY_WIDTH),
            ])
            .split(area);
            (chunks[1], Some(chunks[3]))
        } else {
            let chunks = Layout::horizontal([
                Constraint::Length(Self::GUTTER),
                Constraint::Min(1),
                Constraint::Length(Self::GUTTER),
            ])
            .split(area);
            (chunks[1], None)
        }
    }

    fn split_side_column(side: Option<Rect>, info_lines: usize) -> (Option<Rect>, Option<Rect>) {
        match side {
            Some(col) => {
                let col = Rect { width: col.width.saturating_sub(Self::GUTTER), ..col };
                let card_rows = u16::try_from(info_lines + CARD_BORDER_ROWS).unwrap_or(u16::MAX);
                let context_height = card_rows.min(col.height.saturating_sub(6));
                let parts = Layout::vertical([Constraint::Length(context_height), Constraint::Length(Self::GUTTER), Constraint::Min(1)]).split(col);
                (Some(parts[0]), Some(parts[2]))
            }
            None => (None, None),
        }
    }

    pub fn split(
        area: Rect,
        input_lines: usize,
        thinking_lines: usize,
        delegate_lines: usize,
        has_summary: bool,
        info_lines: usize,
    ) -> LayoutResult {
        let bands = Layout::vertical([Constraint::Length(Self::HEADER_HEIGHT), Constraint::Min(1)]).split(area);
        let header = bands[0];
        let (main, side) = Self::split_columns(bands[1]);

        let (tool_info, diff) = Self::split_side_column(side, info_lines);

        let content = input_lines.clamp(1, 8) as u16;
        let input_h = (content + COMPOSER_CHROME_ROWS).min(main.height.saturating_sub(5));
        let thinking_h: u16 = if thinking_lines == 0 { 0 } else { (THINKING_CHROME_ROWS + thinking_lines.min(12)) as u16 };
        let delegate_h: u16 = delegate_lines.min(8) as u16;

        let mut constraints: Vec<Constraint> = vec![Constraint::Min(1)];
        if thinking_h > 0 { constraints.push(Constraint::Length(thinking_h)); }
        if delegate_h > 0 { constraints.push(Constraint::Length(delegate_h)); }
        if has_summary { constraints.push(Constraint::Length(1)); }
        constraints.push(Constraint::Length(input_h));

        let rows = Layout::vertical(constraints).split(main);
        let mut row_index = 0;
        let messages = rows[row_index]; row_index += 1;
        let thinking = if thinking_h > 0 { let r = Some(rows[row_index]); row_index += 1; r } else { None };
        let delegate = if delegate_h > 0 { let r = Some(rows[row_index]); row_index += 1; r } else { None };
        let summary = if has_summary { let r = Some(rows[row_index]); row_index += 1; r } else { None };
        let input = rows[row_index];

        LayoutResult { diff, tool_info, messages, thinking, delegate, summary, input, header }
    }
}
