use stynx_core::{ContentBlock, Conversation, Message, Role};
use serde_json::{Value, json};

pub(super) fn translate_messages(conv: &Conversation) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    if let Some(sys) = &conv.system {
        if !sys.is_empty() {
            out.push(json!({ "role": "system", "content": sys }));
        }
    }
    for msg in &conv.messages {
        match msg.role {
            Role::User => {
                push_user(msg, &mut out);
            }
            Role::Assistant => {
                push_assistant(msg, &mut out);
            }
        }
    }
    sanitize_tool_calls(out)
}

fn sanitize_tool_calls(messages: Vec<Value>) -> Vec<Value> {
    let tool_role = Value::String("tool".into());
    let assistant_role = Value::String("assistant".into());
    let mut result: Vec<Value> = Vec::with_capacity(messages.len());
    let mut i = 0;

    while i < messages.len() {
        let message = &messages[i];
        let role = message.get("role");

        if role == Some(&tool_role) {
            i += 1;
            continue;
        }

        result.push(message.clone());

        let calls = if role == Some(&assistant_role) {
            message.get("tool_calls").and_then(Value::as_array)
        } else {
            None
        };

        if let Some(calls) = calls {
            let (provided, next_index) = read_tool_results(&messages, i + 1, &tool_role);
            push_tool_results(calls, provided, &mut result);
            i = next_index;
            continue;
        }

        i += 1;
    }

    result
}

fn read_tool_results(
    messages: &[Value],
    start: usize,
    tool_role: &Value,
) -> (std::collections::HashMap<String, Value>, usize) {
    let mut provided: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
    let mut j = start;
    while j < messages.len() && messages[j].get("role") == Some(tool_role) {
        if let Some(id) = messages[j].get("tool_call_id").and_then(Value::as_str) {
            provided.insert(id.to_string(), messages[j].clone());
        }
        j += 1;
    }
    (provided, j)
}

fn push_tool_results(
    calls: &[Value],
    mut provided: std::collections::HashMap<String, Value>,
    result: &mut Vec<Value>,
) {
    let expected: Vec<String> = calls
        .iter()
        .filter_map(|c| c.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();

    for id in &expected {
        if let Some(found) = provided.remove(id) {
            result.push(found);
        } else {
            result.push(json!({
                "role": "tool",
                "tool_call_id": id,
                "content": "[no result: the tool call was interrupted before completion]",
            }));
        }
    }
}

fn push_user(msg: &Message, out: &mut Vec<Value>) {
    let mut text_parts: Vec<String> = Vec::new();
    let mut tool_results: Vec<(String, String, bool)> = Vec::new();
    for block in &msg.content {
        match block {
            ContentBlock::Text { text } => text_parts.push(text.clone()),
            ContentBlock::ToolResult { tool_use_id, content, is_error } => {
                tool_results.push((tool_use_id.clone(), content.clone(), is_error.unwrap_or(false)));
            }
            _ => {}
        }
    }
    for (id, content, is_error) in &tool_results {
        let body = if *is_error {
            format!("[error] {content}")
        } else {
            content.clone()
        };
        out.push(json!({
            "role": "tool",
            "tool_call_id": id,
            "content": body,
        }));
    }
    if !text_parts.is_empty() {
        out.push(json!({
            "role": "user",
            "content": text_parts.join("\n"),
        }));
    }
}

fn push_assistant(msg: &Message, out: &mut Vec<Value>) {
    let mut text_parts: Vec<String> = Vec::new();
    let mut reasoning_parts: Vec<String> = Vec::new();
    let mut tool_calls: Vec<Value> = Vec::new();
    for block in &msg.content {
        match block {
            ContentBlock::Text { text } => text_parts.push(text.clone()),
            ContentBlock::Thinking { thinking } => reasoning_parts.push(thinking.clone()),
            ContentBlock::ToolUse { id, name, input } => {
                tool_calls.push(json!({
                    "id": id,
                    "type": "function",
                    "function": {
                        "name": name,
                        "arguments": serde_json::to_string(input).unwrap_or_else(|_| "{}".into()),
                    }
                }));
            }
            ContentBlock::ToolResult { .. } | ContentBlock::Image { .. } => {}
        }
    }
    let content = if text_parts.is_empty() {
        Value::Null
    } else {
        Value::String(text_parts.join("\n"))
    };
    let mut assistant_json = serde_json::Map::new();
    assistant_json.insert("role".into(), json!("assistant"));
    assistant_json.insert("content".into(), content);

    if !reasoning_parts.is_empty() {
        assistant_json.insert("reasoning_content".into(), Value::String(reasoning_parts.join("\n")));
    }
    if !tool_calls.is_empty() {
        assistant_json.insert("tool_calls".into(), Value::Array(tool_calls));
    }
    out.push(Value::Object(assistant_json));
}
