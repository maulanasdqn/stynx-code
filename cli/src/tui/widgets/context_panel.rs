use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Widget, Wrap},
};

use crate::tui::state::{AppState, DiffLineKind, ToolUseStatus};
use crate::tui::theme;

pub struct FileChange {
    pub path: String,
    pub added: usize,
    pub removed: usize,
}

const MAX_FILES: usize = 8;

pub fn list_modified_files(state: &AppState) -> Vec<FileChange> {
    let mut files: Vec<FileChange> = Vec::new();
    for message in &state.conversation.messages {
        for tool in &message.tool_uses {
            if !matches!(tool.name.as_str(), "file_edit" | "file_write") || tool.status != ToolUseStatus::Completed {
                continue;
            }
            let Some(path) = extract_tool_path(&tool.input_json) else { continue };
            let (mut added, mut removed) = tool.diff.iter().fold((0, 0), |(a, r), line| match line.kind {
                DiffLineKind::Added => (a + 1, r),
                DiffLineKind::Removed => (a, r + 1),
                DiffLineKind::Context => (a, r),
            });
            if tool.diff.is_empty() && tool.name == "file_write" {
                added = count_content_lines(&tool.input_json);
                removed = 0;
            }
            match files.iter_mut().find(|file| file.path == path) {
                Some(file) => {
                    file.added += added;
                    file.removed += removed;
                }
                None => files.push(FileChange { path, added, removed }),
            }
        }
    }
    files
}

fn extract_tool_path(input: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(input).ok()?;
    value.get("file_path").or_else(|| value.get("path"))?.as_str().map(str::to_string)
}

fn count_content_lines(input: &str) -> usize {
    serde_json::from_str::<serde_json::Value>(input)
        .ok()
        .and_then(|value| value.get("content").and_then(|c| c.as_str()).map(|c| c.lines().count()))
        .unwrap_or(0)
}

fn format_relative_path(path: &str, cwd: &str, max: usize) -> String {
    let relative = path.strip_prefix(cwd).map(|p| p.trim_start_matches('/')).unwrap_or(path);
    let chars: Vec<char> = relative.chars().collect();
    if chars.len() <= max {
        return relative.to_string();
    }
    let keep = max.saturating_sub(1);
    format!("…{}", chars[chars.len() - keep..].iter().collect::<String>())
}

fn compact_tokens(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1}k", n as f64 / 1_000.0),
        _ => format!("{:.2}M", n as f64 / 1_000_000.0),
    }
}

fn build_header_line(title: &str) -> Line<'static> {
    Line::from(Span::styled(
        format!("  {title}"),
        Style::default().fg(theme::get_text()).add_modifier(Modifier::BOLD),
    ))
}

fn build_panel_title(state: &AppState) -> String {
    if state.sidebar.title.trim().is_empty() {
        state.cwd.trim_end_matches('/').rsplit('/').next().unwrap_or("stynx").to_string()
    } else {
        state.sidebar.title.clone()
    }
}

fn build_context_lines(state: &AppState, dim: Style) -> Vec<Line<'static>> {
    let used = state.last_input_tokens;
    let window = state.context_window.max(1);
    let percent = (used as f64 / window as f64 * 100.0).min(100.0);
    let percent_color = match percent {
        p if p >= 85.0 => theme::get_error(),
        p if p >= 60.0 => theme::get_warning(),
        _ => theme::get_text_muted(),
    };
    vec![
        Line::from(Span::styled(format!("  {} tokens", compact_tokens(used)), dim)),
        Line::from(Span::styled(
            format!("  {percent:.0}% of {} used", compact_tokens(window)),
            Style::default().fg(percent_color),
        )),
        Line::from(Span::styled(format!("  ${:.2} spent", state.total_cost), dim)),
    ]
}

fn build_file_line(file: &FileChange, cwd: &str, width: usize) -> Line<'static> {
    let stats = format!("+{} -{}", file.added, file.removed).len();
    let room = width.saturating_sub(stats + 4).max(8);
    let mut spans = vec![Span::styled(
        format!("  {} ", format_relative_path(&file.path, cwd, room)),
        Style::default().fg(theme::get_text()),
    )];
    if file.added > 0 {
        spans.push(Span::styled(format!("+{} ", file.added), Style::default().fg(theme::get_success())));
    }
    if file.removed > 0 {
        spans.push(Span::styled(format!("-{}", file.removed), Style::default().fg(theme::get_error())));
    }
    Line::from(spans)
}

fn build_file_lines(state: &AppState, width: usize, dim: Style) -> Vec<Line<'static>> {
    let files = list_modified_files(state);
    let mut lines = Vec::new();
    if files.is_empty() {
        lines.push(Line::from(Span::styled("  No changes yet", dim)));
    }
    lines.extend(files.iter().rev().take(MAX_FILES).map(|file| build_file_line(file, &state.cwd, width)));
    if files.len() > MAX_FILES {
        lines.push(Line::from(Span::styled(format!("  +{} more", files.len() - MAX_FILES), dim)));
    }
    lines
}

pub fn render_panel_lines(state: &AppState, width: usize) -> Vec<Line<'static>> {
    let dim = Style::default().fg(theme::get_text_muted());
    let mut lines = vec![Line::from("")];
    lines.push(build_header_line(&build_panel_title(state)));
    lines.push(Line::from(""));
    lines.push(build_header_line("Context"));
    lines.extend(build_context_lines(state, dim));
    lines.push(Line::from(""));
    lines.push(build_header_line("Modified Files"));
    lines.extend(build_file_lines(state, width, dim));
    lines
}

pub struct ContextPanel<'a> {
    pub state: &'a AppState,
}

impl<'a> Widget for ContextPanel<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        buf.set_style(area, Style::default().bg(theme::get_background_panel()));
        Paragraph::new(render_panel_lines(self.state, usize::from(area.width)))
            .wrap(Wrap { trim: false })
            .style(Style::default().bg(theme::get_background_panel()))
            .render(area, buf);
    }
}
