use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::Line,
    widgets::{Paragraph, Widget, Wrap},
};

use ratatui::layout::Alignment;

use crate::tui::state::conversation_state::RenderedBlock;
use crate::tui::state::{ConversationState, DisplayMessage};
use crate::tui::theme;

mod block_cache;
mod empty_state;

use block_cache::{refresh_render_cache, BlockOptions};
use empty_state::build_empty_lines;

pub struct MessageList<'a> {
    pub state: &'a mut ConversationState,
    pub spinner_frame: usize,
    pub tool_details: bool,
    pub thinking_active: bool,
}

impl<'a> MessageList<'a> {
    pub fn new(state: &'a mut ConversationState, spinner_frame: usize) -> Self {
        Self { state, spinner_frame, tool_details: true, thinking_active: false }
    }

    pub fn with_tool_details(mut self, on: bool) -> Self {
        self.tool_details = on;
        self
    }

    pub fn with_thinking_active(mut self, on: bool) -> Self {
        self.thinking_active = on;
        self
    }
}

fn update_scroll_offset(state: &mut ConversationState, total_rows: usize, visible: usize) -> usize {
    if total_rows <= visible {
        state.scroll_offset = 0;
        return 0;
    }
    let max_offset = total_rows - visible;
    let offset = if state.auto_scroll { max_offset } else { state.scroll_offset.min(max_offset) };
    state.scroll_offset = offset;
    offset
}

fn build_visible_lines(cache: &[RenderedBlock], offset: usize, visible: usize) -> (Vec<Line<'static>>, usize) {
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut row = 0usize;
    let mut skip = 0usize;
    let mut started = false;
    for block in cache.iter() {
        let end = row + block.height;
        if end > offset && row < offset + visible {
            if !started {
                skip = offset - row.min(offset);
                started = true;
            }
            lines.extend(block.lines.iter().cloned());
        }
        row = end;
        if row >= offset + visible {
            break;
        }
    }
    (lines, skip)
}

impl<'a> Widget for MessageList<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = Rect {
            x: area.x,
            width: area.width.saturating_sub(1),
            y: area.y + 1,
            height: area.height.saturating_sub(1),
        };

        if self.state.messages.is_empty() {
            render_empty_state(area, buf);
            return;
        }

        let options = BlockOptions {
            width: area.width,
            theme_id: theme::get_current().id,
            spin: super::spinner::FRAMES[self.spinner_frame % super::spinner::FRAMES.len()],
            thinking_active: self.thinking_active,
            tool_details: self.tool_details,
        };
        refresh_render_cache(self.state, &options);

        let trailing = 2usize;
        let total_rows: usize = self.state.render_cache.iter().map(|block| block.height).sum::<usize>() + trailing;
        let visible = area.height as usize;
        self.state.total_lines = total_rows;
        let offset = update_scroll_offset(self.state, total_rows, visible);

        let mut lines: Vec<Line<'static>> = Vec::new();
        if total_rows < visible {
            lines.resize(visible - total_rows, Line::from(""));
        }
        let (block_lines, skip) = build_visible_lines(&self.state.render_cache, offset, visible);
        lines.extend(block_lines);
        lines.push(Line::from(""));
        lines.push(Line::from(""));

        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((u16::try_from(skip).unwrap_or(u16::MAX), 0))
            .render(area, buf);
    }
}

fn compute_tools_signature(msg: &DisplayMessage) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    msg.parts.len().hash(&mut hasher);
    msg.footer.hash(&mut hasher);
    for tool in &msg.tool_uses {
        (tool.status as u8).hash(&mut hasher);
        tool.input_summary.hash(&mut hasher);
        tool.output_preview.hash(&mut hasher);
        tool.output_excerpt.hash(&mut hasher);
        tool.diff.len().hash(&mut hasher);
        tool.live_output.len().hash(&mut hasher);
        tool.sub_progress.len().hash(&mut hasher);
    }
    hasher.finish()
}

fn render_empty_state(area: Rect, buf: &mut Buffer) {
    let content = build_empty_lines();
    let height = u16::try_from(content.len()).unwrap_or(area.height);
    let top_pad = area.height.saturating_sub(height) / 2;
    let mut lines: Vec<Line<'static>> = vec![Line::from(""); usize::from(top_pad)];
    lines.extend(content);
    Paragraph::new(lines).alignment(Alignment::Center).render(area, buf);
}
