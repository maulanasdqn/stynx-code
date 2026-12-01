use stynx_core::{StopReason, StreamEvent, UsageStats};
use serde_json::Value;

pub fn parse_sse_block(block: &str) -> Option<(String, String)> {
    let mut event_type = String::new();
    let mut payload = String::new();
    for line in block.lines() {
        if let Some(val) = line.strip_prefix("event: ") {
            event_type = val.to_string();
        } else if let Some(val) = line.strip_prefix("data: ") {
            payload = val.to_string();
        }
    }
    if payload.is_empty() { None } else { Some((event_type, payload)) }
}

pub fn parse_sse_event(event_type: &str, data: &str) -> Vec<StreamEvent> {
    let v: Value = match serde_json::from_str(data) {
        Ok(v) => v,
        Err(_) => return vec![],
    };

    match event_type {
        "message_start" => parse_message_start(&v),
        "content_block_start" => parse_block_start(&v),
        "content_block_delta" => parse_block_delta(&v),
        "content_block_stop" => vec![],
        "message_delta" => parse_message_delta(&v),
        "error" => parse_api_error(&v),
        _ => vec![],
    }
}

fn parse_message_start(event: &Value) -> Vec<StreamEvent> {
    if let Some(usage) = event.get("message").and_then(|m| m.get("usage")) {
        let input_tokens = usage
            .get("input_tokens")
            .and_then(|t| t.as_u64())
            .unwrap_or(0);
        vec![StreamEvent::Usage {
            stats: UsageStats {
                input_tokens,
                output_tokens: 0,
            },
        }]
    } else {
        vec![]
    }
}

fn parse_block_start(event: &Value) -> Vec<StreamEvent> {
    let Some(cb) = event.get("content_block") else {
        return vec![];
    };
    match cb.get("type").and_then(|t| t.as_str()) {
        Some("tool_use") => {
            let id = cb.get("id").and_then(|v| v.as_str()).unwrap_or_default();
            let name = cb.get("name").and_then(|v| v.as_str()).unwrap_or_default();
            vec![StreamEvent::ToolUseStart {
                id: id.to_string(),
                name: name.to_string(),
            }]
        }
        Some("text") => {
            let text = cb.get("text").and_then(|v| v.as_str()).unwrap_or_default();
            if text.is_empty() {
                vec![]
            } else {
                vec![StreamEvent::ContentDelta {
                    text: text.to_string(),
                }]
            }
        }
        Some("thinking") => {

            vec![]
        }
        _ => vec![],
    }
}

fn parse_block_delta(event: &Value) -> Vec<StreamEvent> {
    let Some(delta) = event.get("delta") else {
        return vec![];
    };
    match delta.get("type").and_then(|t| t.as_str()) {
        Some("text_delta") => {
            if let Some(text) = delta.get("text").and_then(|t| t.as_str()) {
                vec![StreamEvent::ContentDelta {
                    text: text.to_string(),
                }]
            } else {
                vec![]
            }
        }
        Some("input_json_delta") => {
            if let Some(json) = delta.get("partial_json").and_then(|j| j.as_str()) {
                vec![StreamEvent::ToolUseDelta {
                    json_chunk: json.to_string(),
                }]
            } else {
                vec![]
            }
        }
        Some("thinking_delta") => {
            if let Some(text) = delta.get("thinking").and_then(|t| t.as_str()) {
                vec![StreamEvent::ThinkingDelta {
                    text: text.to_string(),
                }]
            } else {
                vec![]
            }
        }
        _ => vec![],
    }
}

fn parse_message_delta(event: &Value) -> Vec<StreamEvent> {
    let mut events = Vec::new();

    let output_tokens = event
        .get("usage")
        .and_then(|u| u.get("output_tokens"))
        .and_then(|t| t.as_u64())
        .unwrap_or(0);
    if output_tokens > 0 {
        events.push(StreamEvent::Usage {
            stats: UsageStats {
                input_tokens: 0,
                output_tokens,
            },
        });
    }

    if let Some(reason_str) = event
        .get("delta")
        .and_then(|d| d.get("stop_reason"))
        .and_then(|r| r.as_str())
    {
        let reason = match reason_str {
            "end_turn" => StopReason::EndTurn,
            "tool_use" => StopReason::ToolUse,
            "max_tokens" => StopReason::MaxTokens,
            _ => StopReason::EndTurn,
        };
        events.push(StreamEvent::Stop { reason });
    }

    events
}

fn parse_api_error(event: &Value) -> Vec<StreamEvent> {
    let message = event
        .get("error")
        .and_then(|e| e.get("message"))
        .and_then(|m| m.as_str())
        .unwrap_or("unknown API error");
    vec![StreamEvent::Error {
        message: message.to_string(),
    }]
}
