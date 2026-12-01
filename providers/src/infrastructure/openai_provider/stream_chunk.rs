use stynx_core::{StopReason, StreamEvent, UsageStats};
use serde_json::Value;

#[derive(Default)]
pub(super) struct StreamingToolCall {
    id: String,
    name: String,
    started: bool,
}

pub(super) fn translate_chunk(
    chunk: &Value,
    tool_calls: &mut Vec<StreamingToolCall>,
    out: &mut Vec<StreamEvent>,
) {
    push_usage(chunk, out);

    let Some(choice) = chunk.get("choices").and_then(|c| c.as_array()).and_then(|a| a.first()) else {
        return;
    };

    if let Some(delta) = choice.get("delta") {
        push_delta(delta, tool_calls, out);
    }

    push_stop_reason(choice, out);
}

fn push_usage(chunk: &Value, out: &mut Vec<StreamEvent>) {
    if let Some(usage) = chunk.get("usage").filter(|u| !u.is_null()) {
        let input = usage.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0);
        let output = usage.get("completion_tokens").and_then(Value::as_u64).unwrap_or(0);
        if input > 0 || output > 0 {
            out.push(StreamEvent::Usage {
                stats: UsageStats { input_tokens: input, output_tokens: output },
            });
        }
    }
}

fn push_delta(delta: &Value, tool_calls: &mut Vec<StreamingToolCall>, out: &mut Vec<StreamEvent>) {
    if let Some(text) = delta.get("reasoning_content").and_then(Value::as_str) {
        if !text.is_empty() {
            out.push(StreamEvent::ThinkingDelta { text: text.to_string() });
        }
    }
    if let Some(text) = delta.get("content").and_then(Value::as_str) {
        if !text.is_empty() {
            out.push(StreamEvent::ContentDelta { text: text.to_string() });
        }
    }
    if let Some(calls) = delta.get("tool_calls").and_then(Value::as_array) {
        for call in calls {
            push_tool_call(call, tool_calls, out);
        }
    }
}

fn push_tool_call(call: &Value, tool_calls: &mut Vec<StreamingToolCall>, out: &mut Vec<StreamEvent>) {
    let call_index = call.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
    while tool_calls.len() <= call_index {
        tool_calls.push(StreamingToolCall::default());
    }
    let slot = &mut tool_calls[call_index];
    if let Some(id) = call.get("id").and_then(Value::as_str) {
        if !id.is_empty() {
            slot.id = id.to_string();
        }
    }
    if let Some(func) = call.get("function") {
        slot.push_function(func, out);
    }
}

impl StreamingToolCall {
    fn push_function(&mut self, function: &Value, out: &mut Vec<StreamEvent>) {
        if let Some(name) = function.get("name").and_then(Value::as_str) {
            if !name.is_empty() {
                self.name = name.to_string();
            }
        }
        if !self.started && !self.id.is_empty() && !self.name.is_empty() {
            self.started = true;
            out.push(StreamEvent::ToolUseStart {
                id: self.id.clone(),
                name: self.name.clone(),
            });
        }
        if let Some(args) = function.get("arguments").and_then(Value::as_str) {
            if !args.is_empty() {
                out.push(StreamEvent::ToolUseDelta { json_chunk: args.to_string() });
            }
        }
    }
}

fn push_stop_reason(choice: &Value, out: &mut Vec<StreamEvent>) {
    if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
        let stop = match reason {
            "tool_calls" | "function_call" => StopReason::ToolUse,
            "length" => StopReason::MaxTokens,
            _ => StopReason::EndTurn,
        };
        out.push(StreamEvent::Stop { reason: stop });
    }
}
