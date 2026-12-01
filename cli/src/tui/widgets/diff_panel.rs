use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};
use unicode_width::UnicodeWidthStr;

use crate::tui::state::{AppState, DiffLine, DiffLineKind, DisplayToolUse, ToolUseStatus};
use crate::tui::theme;
use crate::tui::widgets::surface::paint_soft_surface;

const DIFF_TINT: f32 = 0.18;
const HEADER_ROWS: u16 = 2;

pub struct DiffPanel<'a> {
    pub state: &'a mut AppState,
}

impl<'a> DiffPanel<'a> {
    pub fn new(state: &'a mut AppState) -> Self {
        Self { state }
    }
}

fn extract_tool_path(input: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(input).ok()?;
    value.get("file_path").or_else(|| value.get("path"))?.as_str().map(str::to_string)
}

fn truncate_text(text: &str, width: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= width {
        return text.to_string();
    }
    let keep = width.saturating_sub(1);
    format!("{}…", chars[..keep].iter().collect::<String>())
}

fn truncate_path(path: &str, width: usize) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= width {
        return path.to_string();
    }
    let keep = width.saturating_sub(1);
    format!("…{}", chars[chars.len() - keep..].iter().collect::<String>())
}

fn build_padded_line(mut spans: Vec<Span<'static>>, width: usize, fill: Color) -> Line<'static> {
    let used: usize = spans.iter().map(|span| span.content.width()).sum();
    spans.push(Span::raw(" ".repeat(width.saturating_sub(used))));
    Line::from(spans).style(Style::default().bg(fill))
}

fn build_edit_header(tool: &DisplayToolUse, cwd: &str, width: usize) -> Line<'static> {
    let path = extract_tool_path(&tool.input_json).unwrap_or_else(|| tool.name.clone());
    let path = path.strip_prefix(cwd).map(|p| p.trim_start_matches('/').to_string()).unwrap_or(path);
    let added = tool.diff.iter().filter(|line| line.kind == DiffLineKind::Added).count();
    let removed = tool.diff.iter().filter(|line| line.kind == DiffLineKind::Removed).count();
    let stats = format!(" +{added} −{removed} ");
    let badge = if tool.name == "file_write" { " A " } else { " M " };
    let room = width.saturating_sub(stats.width() + badge.width() + 4).max(8);
    let primary = theme::get_primary();
    let element = theme::get_background_element();
    let name = truncate_path(&path, room);
    let gap = room.saturating_sub(name.width());
    build_padded_line(vec![
        Span::styled(" ▾ ", Style::default().fg(theme::get_text_muted())),
        Span::styled(name, Style::default().fg(theme::get_text()).add_modifier(Modifier::BOLD)),
        Span::raw(" ".repeat(gap)),
        Span::styled(format!(" +{added}"), Style::default().fg(theme::get_success())),
        Span::styled(format!(" −{removed} "), Style::default().fg(theme::get_error())),
        Span::styled(badge, Style::default().fg(theme::compute_contrast_text(primary)).bg(primary).add_modifier(Modifier::BOLD)),
    ], width, element)
}

fn build_diff_line(line: &DiffLine, width: usize) -> Line<'static> {
    let base = theme::get_background_panel();
    let (sign, sign_color, text_color, fill) = match line.kind {
        DiffLineKind::Added => ("+", theme::get_success(), theme::get_text(), theme::blend(theme::get_success(), base, DIFF_TINT)),
        DiffLineKind::Removed => ("-", theme::get_error(), theme::get_text(), theme::blend(theme::get_error(), base, DIFF_TINT)),
        DiffLineKind::Context => (" ", theme::get_text_muted(), theme::get_text_muted(), base),
    };
    build_padded_line(vec![
        Span::styled(format!(" {sign} "), Style::default().fg(sign_color)),
        Span::styled(truncate_text(&line.text.replace('\t', "  "), width.saturating_sub(4).max(1)), Style::default().fg(text_color)),
    ], width, fill)
}

fn render_diff_lines(state: &AppState, width: usize) -> (Vec<Line<'static>>, usize) {
    let tools: Vec<&DisplayToolUse> = state
        .conversation
        .messages
        .iter()
        .flat_map(|message| message.tool_uses.iter())
        .filter(|tool| matches!(tool.name.as_str(), "file_edit" | "file_write"))
        .filter(|tool| tool.status == ToolUseStatus::Completed && !tool.diff.is_empty())
        .collect();
    let mut lines: Vec<Line<'static>> = Vec::new();
    for tool in tools.iter().rev() {
        if !lines.is_empty() {
            lines.push(Line::from(""));
        }
        lines.push(build_edit_header(tool, &state.cwd, width));
        lines.extend(tool.diff.iter().map(|line| build_diff_line(line, width)));
    }
    (lines, tools.len())
}

fn build_panel_title(edits: usize, is_focused: bool) -> Line<'static> {
    let mut title = Line::from(Span::styled("Changes", Style::default().fg(theme::get_text()).add_modifier(Modifier::BOLD)));
    if edits > 0 {
        let style = Style::default().fg(theme::get_text()).bg(theme::get_background_element());
        title.spans.push(Span::raw("  "));
        title.spans.push(Span::styled(format!(" {edits} "), style));
    }
    if is_focused {
        title.spans.push(Span::styled("  ●", Style::default().fg(theme::get_primary())));
    }
    title
}

fn render_empty_state(inner: Rect, buf: &mut Buffer) {
    let middle = inner.height / 2;
    let lines = vec![
        Line::from(Span::styled("◇", Style::default().fg(theme::get_text_muted()))),
        Line::from(Span::styled("No changes yet", Style::default().fg(theme::get_text_muted()))),
    ];
    let area = Rect { y: inner.y + middle.saturating_sub(1), height: inner.height.saturating_sub(middle.saturating_sub(1)), ..inner };
    Paragraph::new(lines).alignment(Alignment::Center).render(area, buf);
}

impl<'a> Widget for DiffPanel<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let inner = paint_soft_surface(area, buf, theme::get_background_panel());
        let (body, edits) = render_diff_lines(self.state, usize::from(inner.width));
        buf.set_line(inner.x, inner.y, &build_panel_title(edits, self.state.diff_panel.focused), inner.width);
        let list = Rect { y: inner.y + HEADER_ROWS, height: inner.height.saturating_sub(HEADER_ROWS), ..inner };
        if body.is_empty() {
            render_empty_state(list, buf);
            return;
        }
        let visible = usize::from(list.height).max(1);
        let max_scroll = body.len().saturating_sub(visible);
        let scroll = self.state.diff_panel.scroll.min(max_scroll);
        self.state.diff_panel.scroll = scroll;
        if body.len() > visible {
            let position = format!("{} / {}", (scroll + visible).min(body.len()), body.len());
            let x = inner.x + inner.width.saturating_sub(u16::try_from(position.width()).unwrap_or(0));
            buf.set_string(x, inner.y, position, Style::default().fg(theme::get_text_muted()));
        }
        let lines: Vec<Line<'static>> = body.into_iter().skip(scroll).take(visible).collect();
        Paragraph::new(lines).render(list, buf);
    }
}
