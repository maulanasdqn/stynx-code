use std::sync::Arc;

use stynx_code_engine::{EngineEvent, QueryEngine};
use stynx_code_types::{ContentBlock, Conversation, Message, Role};

use super::{BenchTask, PER_TASK_TIMEOUT};

pub(super) async fn judge(engine: &QueryEngine, task: &BenchTask, output: &str) -> (u8, String) {
    const JUDGE_SYSTEM: &str = "You are a strict, fair grader for an engineering \
benchmark. You score a single deliverable against a rubric on a 0–10 integer \
scale. Be calibrated: 10 is flawless, 6 is the minimum acceptable bar, 0 is \
wrong or empty. Ignore formatting noise — grade the actual deliverable. \
Respond with ONLY a JSON object: {\"score\": <int 0-10>, \"reason\": \"<one short sentence>\"}.";

    let user = format!(
        "TASK:\n{prompt}\n\nRUBRIC:\n{rubric}\n\nINTERN'S ANSWER:\n{output}\n\n\
Score the answer per the rubric. Respond with only the JSON object.",
        prompt = task.prompt,
        rubric = task.rubric,
        output = output,
    );

    let conv = Conversation {
        system: Some(JUDGE_SYSTEM.to_string()),
        messages: vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text { text: user }],
        }],
    };

    let text = Arc::new(std::sync::Mutex::new(String::new()));
    let sink = text.clone();
    let run = engine.run(conv, move |event| {
        if let EngineEvent::TextDelta(t) = event {
            sink.lock().unwrap().push_str(&t);
        }
    });

    match tokio::time::timeout(PER_TASK_TIMEOUT, run).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => return (0, format!("judge error: {e}")),
        Err(_) => return (0, "judge timed out".to_string()),
    }

    let raw = text.lock().unwrap().clone();
    parse_verdict(&raw)
}

fn parse_verdict(raw: &str) -> (u8, String) {
    if let (Some(start), Some(end)) = (raw.find('{'), raw.rfind('}')) {
        if end > start {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw[start..=end]) {
                let score = v.get("score").and_then(|s| s.as_i64()).unwrap_or(-1);
                if (0..=10).contains(&score) {
                    let reason = v
                        .get("reason")
                        .and_then(|r| r.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    return (score as u8, reason);
                }
            }
        }
    }

    let mut digits = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if !digits.is_empty() {
            if let Ok(n) = digits.parse::<i64>() {
                if (0..=10).contains(&n) {
                    return (n as u8, raw.trim().chars().take(120).collect());
                }
            }
            digits.clear();
        }
    }
    (0, format!("unparseable verdict: {}", raw.trim().chars().take(120).collect::<String>()))
}
