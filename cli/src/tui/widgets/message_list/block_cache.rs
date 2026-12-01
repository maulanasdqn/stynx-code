use ratatui::{
    text::Line,
    widgets::{Paragraph, Wrap},
};

use crate::tui::state::conversation_state::{BlockKey, RenderedBlock};
use crate::tui::state::{ConversationState, DisplayMessage, ToolUseStatus};
use crate::tui::widgets::message_block::render_message;
use super::compute_tools_signature;

pub(super) struct BlockOptions {
    pub(super) width: u16,
    pub(super) theme_id: &'static str,
    pub(super) spin: char,
    pub(super) thinking_active: bool,
    pub(super) tool_details: bool,
}

fn build_block_key(message: &DisplayMessage, options: &BlockOptions) -> BlockKey {
    let running_tool = message.tool_uses.iter().any(|t| t.status == ToolUseStatus::Running);
    let live_spinner = running_tool || (message.is_streaming && options.thinking_active && message.content.trim().is_empty());
    BlockKey {
        content_len: message.content.len(),
        thinking_len: message.thinking.len(),
        streaming: message.is_streaming,
        width: options.width,
        theme: options.theme_id,
        spin: if live_spinner { options.spin } else { ' ' },
        tools: compute_tools_signature(message),
        details: options.tool_details,
    }
}

fn build_rendered_block(message: &DisplayMessage, key: BlockKey, options: &BlockOptions) -> RenderedBlock {
    let width = options.width;
    let mut lines = render_message(message, usize::from(width), options.spin, options.thinking_active, options.tool_details);
    lines.push(Line::from(""));
    let height = Paragraph::new(lines.clone()).wrap(Wrap { trim: false }).line_count(width);
    RenderedBlock { key, lines, height }
}

pub(super) fn refresh_render_cache(state: &mut ConversationState, options: &BlockOptions) {
    let messages = &state.messages;
    let cache = &mut state.render_cache;
    cache.truncate(messages.len());

    for (i, message) in messages.iter().enumerate() {
        let key = build_block_key(message, options);
        if cache.get(i).is_some_and(|block| block.key == key) {
            continue;
        }
        let block = build_rendered_block(message, key, options);
        if i < cache.len() {
            cache[i] = block;
        } else {
            cache.push(block);
        }
    }
}
