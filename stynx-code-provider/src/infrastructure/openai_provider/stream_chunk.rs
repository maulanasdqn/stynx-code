use stynx_code_types::{StopReason, StreamEvent, UsageStats};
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
    if let Some(usage) = chunk.get("usage").filter(|u| !u.is_null()) {
        let input = usage.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0);
        let output = usage.get("completion_tokens").and_then(Value::as_u64).unwrap_or(0);
        if input > 0 || output > 0 {
            out.push(StreamEvent::Usage {
                stats: UsageStats { input_tokens: input, output_tokens: output },
            });
        }
    }

    let Some(choice) = chunk.get("choices").and_then(|c| c.as_array()).and_then(|a| a.first()) else {
        return;
    };

    if let Some(delta) = choice.get("delta") {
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
                    if let Some(name) = func.get("name").and_then(Value::as_str) {
                        if !name.is_empty() {
                            slot.name = name.to_string();
                        }
                    }
                    if !slot.started && !slot.id.is_empty() && !slot.name.is_empty() {
                        slot.started = true;
                        out.push(StreamEvent::ToolUseStart {
                            id: slot.id.clone(),
                            name: slot.name.clone(),
                        });
                    }
                    if let Some(args) = func.get("arguments").and_then(Value::as_str) {
                        if !args.is_empty() {
                            out.push(StreamEvent::ToolUseDelta { json_chunk: args.to_string() });
                        }
                    }
                }
            }
        }
    }

    if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
        let stop = match reason {
            "tool_calls" | "function_call" => StopReason::ToolUse,
            "length" => StopReason::MaxTokens,
            _ => StopReason::EndTurn,
        };
        out.push(StreamEvent::Stop { reason: stop });
    }
}
