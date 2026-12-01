use gpui_kit::Context;

use crate::domain::models::Turn;
use crate::runtime;
use crate::state::tool_title::{extract_field, format_title};

use super::tool_cards::{HIDDEN_TOOLS, TOOL_DETAIL_CHARS, apply_badge};
use super::{Attachment, ChatState, FeedItem, FeedKind, ToolCard};

impl ChatState {
    pub fn start_new_session(&mut self, cx: &mut Context<Self>) {
        if self.streaming {
            return;
        }
        let Some(session) = self.app.read(cx).session() else { return };
        cx.spawn(async move |this, cx| {
            let _ = runtime::spawn(async move { session.new_session().await }).await;
            this.update(cx, |chat, cx| {
                chat.reset(cx);
                chat.set_status("Ready", cx);
            })
            .ok();
        })
        .detach();
    }

    pub fn open_session(&mut self, id: String, cx: &mut Context<Self>) {
        if self.streaming {
            return;
        }
        let Some(session) = self.app.read(cx).session() else { return };
        cx.spawn(async move |this, cx| {
            let Ok(turns) = runtime::spawn(async move { session.load_session(&id).await }).await
            else {
                return;
            };
            this.update(cx, |chat, cx| {
                chat.reset(cx);
                chat.replay(turns, cx);
                chat.set_status("Loaded session", cx);
            })
            .ok();
        })
        .detach();
    }

    fn replay(&mut self, turns: Vec<Turn>, cx: &mut Context<Self>) {
        for turn in turns {
            let id = self.next_id();
            match turn.role.as_str() {
                "tool" => {
                    let name = turn.tool_name.clone().unwrap_or_default();
                    if HIDDEN_TOOLS.contains(&name.as_str()) {
                        continue;
                    }
                    let input = turn.tool_input.clone().unwrap_or_default();
                    let output = turn.tool_output.clone().unwrap_or_default();
                    let mut tool = ToolCard {
                        tool_id: format!("replay-{id}"),
                        title: format_title(&name, &input).unwrap_or_else(|| name.clone()),
                        name: name.clone(),
                        subtitle: None,
                        detail: output.chars().take(TOOL_DETAIL_CHARS).collect(),
                        running: false,
                        is_error: turn.is_error,
                        badge: None,
                        stat: None,
                    };
                    if name == "message_workspace" {
                        if let Some(target) = extract_field(&input, &["target"]) {
                            tool.title = target;
                        }
                        tool.subtitle = extract_field(&input, &["task"]);
                    }
                    apply_badge(&mut tool, &output);
                    self.feed.push(FeedItem { id, kind: FeedKind::Tool(tool) });
                    if !turn.is_error && matches!(name.as_str(), "file_write" | "file_edit") {
                        self.add_file_change(&name, &input, cx);
                    }
                }
                role => {
                    let images = turn
                        .images
                        .into_iter()
                        .filter_map(|payload| Attachment::decode(self.next_id + 1_000_000, payload))
                        .collect();
                    let kind = match role {
                        "user" => FeedKind::User {
                            text: turn.text,
                            images,
                            reference_count: 0,
                            context: None,
                        },
                        "thinking" => FeedKind::Thinking { text: turn.text },
                        _ => FeedKind::Assistant { text: turn.text },
                    };
                    self.feed.push(FeedItem { id, kind });
                }
            }
        }
        cx.notify();
    }
}
