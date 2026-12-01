use gpui_kit::Context;

use crate::state::tool_title::{extract_field, format_title};

use super::{ChatState, FeedItem, FeedKind};

pub(super) const TOOL_DETAIL_CHARS: usize = 2000;
pub(super) const HIDDEN_TOOLS: [&str; 1] = ["ask_user_question"];

#[derive(Clone, Debug)]
pub struct ToolCard {
    pub tool_id: String,
    pub name: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub detail: String,
    pub running: bool,
    pub is_error: bool,
    pub badge: Option<char>,
    pub stat: Option<String>,
}

impl ChatState {
    pub(super) fn start_tool(&mut self, name: String, id: String) {
        self.stream_kind = None;
        self.current_tool_id = id.clone();
        self.tool_inputs.insert(id.clone(), String::new());
        if HIDDEN_TOOLS.contains(&name.as_str()) {
            return;
        }
        let item_id = self.next_id();
        self.feed.push(FeedItem {
            id: item_id,
            kind: FeedKind::Tool(ToolCard {
                tool_id: id,
                title: name.clone(),
                name,
                subtitle: None,
                detail: String::new(),
                running: true,
                is_error: false,
                badge: None,
                stat: None,
            }),
        });
    }

    pub(super) fn append_tool_input(&mut self, chunk: &str) {
        if self.current_tool_id.is_empty() {
            return;
        }
        let buffer = self.tool_inputs.entry(self.current_tool_id.clone()).or_default();
        buffer.push_str(chunk);
        let buffer = buffer.clone();
        let tool_id = self.current_tool_id.clone();
        let Some(tool) = self.feed.iter_mut().rev().find_map(|item| match &mut item.kind {
            FeedKind::Tool(tool) if tool.tool_id == tool_id => Some(tool),
            _ => None,
        }) else {
            return;
        };
        if tool.name == "message_workspace" {
            if let Some(target) = extract_field(&buffer, &["target"]) {
                tool.title = target;
            }
            if let Some(task) = extract_field(&buffer, &["task"]) {
                tool.subtitle = Some(task);
            }
        } else if let Some(title) = format_title(&tool.name, &buffer) {
            tool.title = title;
        }
    }

    pub(super) fn update_tool(&mut self, name: &str, mutate: impl FnOnce(&mut ToolCard)) -> Option<String> {
        let index = self
            .feed
            .iter()
            .rposition(|item| matches!(&item.kind, FeedKind::Tool(t) if t.running && t.name == name))
            .or_else(|| {
                self.feed
                    .iter()
                    .rposition(|item| matches!(&item.kind, FeedKind::Tool(t) if t.name == name))
            })?;
        let FeedKind::Tool(tool) = &mut self.feed[index].kind else { return None };
        mutate(tool);
        Some(tool.tool_id.clone())
    }

    pub(super) fn finish_tool(&mut self, name: &str, output: &str, is_error: bool, cx: &mut Context<Self>) {
        let completed = self.update_tool(name, |tool| {
            tool.running = false;
            tool.is_error = is_error;
            if tool.detail.is_empty() {
                tool.detail = output.chars().take(TOOL_DETAIL_CHARS).collect();
            }
            apply_badge(tool, output);
        });
        if !is_error
            && matches!(name, "file_write" | "file_edit")
            && let Some(tool_id) = completed
        {
            let input = self.tool_inputs.get(&tool_id).cloned().unwrap_or_default();
            self.add_file_change(name, &input, cx);
        }
        self.stream_kind = None;
    }
}

pub(super) fn apply_badge(tool: &mut ToolCard, output: &str) {
    match tool.name.as_str() {
        "file_write" => {
            tool.badge = Some('A');
            if let Some(lines) = output.split(' ').find(|word| {
                !word.is_empty() && word.chars().all(|c| c.is_ascii_digit())
            }) {
                tool.stat = Some(format!("+{lines}"));
            }
        }
        "file_edit" => tool.badge = Some('M'),
        _ => {}
    }
}

pub(super) fn truncate_front(text: &mut String, max_chars: usize) {
    let count = text.chars().count();
    if count > max_chars {
        let cut = text.char_indices().nth(count - max_chars).map(|(at, _)| at).unwrap_or(0);
        text.drain(..cut);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tail_keeps_the_last_characters() {
        let mut text = "abcdef".to_string();
        truncate_front(&mut text, 3);
        assert_eq!(text, "def");
    }

    #[test]
    fn test_write_badge_reads_line_count() {
        let mut tool = ToolCard {
            tool_id: String::new(),
            name: "file_write".into(),
            title: String::new(),
            subtitle: None,
            detail: String::new(),
            running: false,
            is_error: false,
            badge: None,
            stat: None,
        };
        apply_badge(&mut tool, "Wrote 42 lines to x");
        assert_eq!(tool.badge, Some('A'));
        assert_eq!(tool.stat.as_deref(), Some("+42"));
    }
}
