use std::ops::ControlFlow;

use stynx_core::{ContentBlock, StopReason, StreamEvent, UsageStats};
use futures::StreamExt;

use crate::engine::domain::EngineEvent;

struct PendingTool {
    id: String,
    name: String,
    json: String,
}

struct StreamState {
    blocks: Vec<ContentBlock>,
    pending_tool: Option<PendingTool>,
    pending_text: String,
    pending_thinking: String,
    stop_reason: StopReason,
    stream_error: Option<String>,
    last_input_tokens: u64,
}

pub async fn read_stream(
    stream: &mut (impl StreamExt<Item = StreamEvent> + Unpin),
    on_event: &mut (impl FnMut(EngineEvent) + Send),
) -> (Vec<ContentBlock>, StopReason, u64, Option<String>) {
    let mut state = StreamState::new();

    let idle_timeout = std::time::Duration::from_secs(180);
    loop {
        let next = tokio::time::timeout(idle_timeout, stream.next()).await;
        let event = match next {
            Ok(Some(e)) => e,
            Ok(None) => break,
            Err(_) => {
                state.stream_error = Some("provider stream idle for 180s — aborting".to_string());
                break;
            }
        };
        if state.apply(event, on_event).is_break() {
            break;
        }
    }

    state.finish()
}

impl StreamState {
    fn new() -> Self {
        Self {
            blocks: Vec::new(),
            pending_tool: None,
            pending_text: String::new(),
            pending_thinking: String::new(),
            stop_reason: StopReason::EndTurn,
            stream_error: None,
            last_input_tokens: 0,
        }
    }

    fn apply(&mut self, event: StreamEvent, on_event: &mut impl FnMut(EngineEvent)) -> ControlFlow<()> {
        match event {
            StreamEvent::ContentDelta { text } => self.push_text(text, on_event),
            StreamEvent::ThinkingDelta { text } => {
                on_event(EngineEvent::ThinkingDelta(text.clone()));
                self.pending_thinking.push_str(&text);
            }
            StreamEvent::ToolUseStart { id, name } => {
                self.start_tool(PendingTool { id, name, json: String::new() }, on_event);
            }
            StreamEvent::ToolUseDelta { json_chunk } => self.push_tool_input(json_chunk, on_event),
            StreamEvent::Stop { reason } => {
                self.stop_reason = reason;
            }
            StreamEvent::Usage { stats } => self.apply_usage(stats, on_event),
            StreamEvent::Error { message } => {
                self.stream_error = Some(message);
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    }

    fn push_text(&mut self, text: String, on_event: &mut impl FnMut(EngineEvent)) {
        if !self.pending_thinking.is_empty() {
            self.blocks.push(ContentBlock::Thinking {
                thinking: std::mem::take(&mut self.pending_thinking),
            });
        }
        on_event(EngineEvent::TextDelta(text.clone()));
        self.pending_text.push_str(&text);
    }

    fn start_tool(&mut self, tool: PendingTool, on_event: &mut impl FnMut(EngineEvent)) {
        if !self.pending_text.is_empty() {
            self.blocks.push(ContentBlock::Text {
                text: std::mem::take(&mut self.pending_text),
            });
        }
        self.flush_pending_tool();
        on_event(EngineEvent::ToolStart {
            name: tool.name.clone(),
            id: tool.id.clone(),
        });
        self.pending_tool = Some(tool);
    }

    fn push_tool_input(&mut self, json_chunk: String, on_event: &mut impl FnMut(EngineEvent)) {
        on_event(EngineEvent::ToolInput {
            json_chunk: json_chunk.clone(),
        });
        if let Some(ref mut pt) = self.pending_tool {
            pt.json.push_str(&json_chunk);
        }
    }

    fn apply_usage(&mut self, stats: UsageStats, on_event: &mut impl FnMut(EngineEvent)) {
        if stats.input_tokens > 0 {
            self.last_input_tokens = stats.input_tokens;
        }
        on_event(EngineEvent::Usage {
            input_tokens: stats.input_tokens,
            output_tokens: stats.output_tokens,
        });
    }

    fn flush_pending_tool(&mut self) {
        if let Some(pt) = self.pending_tool.take() {
            let input: serde_json::Value = serde_json::from_str(&pt.json)
                .unwrap_or(serde_json::Value::Object(Default::default()));
            self.blocks.push(ContentBlock::ToolUse {
                id: pt.id,
                name: pt.name,
                input,
            });
        }
    }

    fn finish(mut self) -> (Vec<ContentBlock>, StopReason, u64, Option<String>) {
        if !self.pending_thinking.is_empty() {
            self.blocks.push(ContentBlock::Thinking {
                thinking: std::mem::take(&mut self.pending_thinking),
            });
        }

        if !self.pending_text.is_empty() {
            self.blocks.push(ContentBlock::Text { text: std::mem::take(&mut self.pending_text) });
        }

        self.flush_pending_tool();

        (self.blocks, self.stop_reason, self.last_input_tokens, self.stream_error)
    }
}
