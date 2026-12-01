use serde::Deserialize;

const MARKER: &str = "@@QA@@";

#[derive(Deserialize, Clone)]
#[serde(from = "RawOption")]
pub struct QaOption {
    pub label: String,
    pub description: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawOption {
    Label(String),
    Full {
        label: String,
        #[serde(default)]
        description: Option<String>,
    },
}

impl From<RawOption> for QaOption {
    fn from(raw: RawOption) -> Self {
        match raw {
            RawOption::Label(label) => Self { label, description: None },
            RawOption::Full { label, description } => Self { label, description },
        }
    }
}

#[derive(Deserialize, Clone)]
pub struct QaQuestion {
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub header: String,
    #[serde(default, rename = "multiSelect")]
    pub multi_select: bool,
    pub options: Vec<QaOption>,
}

#[derive(Deserialize)]
struct Envelope {
    questions: Vec<QaQuestion>,
}

pub fn parse_qa(raw: &str) -> Option<Vec<QaQuestion>> {
    let json = raw.trim_start().strip_prefix(MARKER)?;
    let mut envelope: Envelope = serde_json::from_str(json).ok()?;
    envelope.questions.retain(|q| !q.options.is_empty());
    for q in &mut envelope.questions {
        if q.question.trim().is_empty() {
            q.question = q.header.clone();
        }
        if q.header.trim().is_empty() {
            q.header = q.question.chars().take(12).collect();
        }
    }
    (!envelope.questions.is_empty()).then_some(envelope.questions)
}

pub fn format_qa_prompt(raw: &str) -> String {
    let Some(json) = raw.trim_start().strip_prefix(MARKER) else { return raw.to_string() };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return "The agent asked a question that could not be shown. Type your answer.".to_string();
    };
    let mut lines = Vec::new();
    for q in value["questions"].as_array().into_iter().flatten() {
        let title = q["question"].as_str().or(q["header"].as_str()).unwrap_or("Question");
        lines.push(title.to_string());
        for opt in q["options"].as_array().into_iter().flatten() {
            let label = opt.as_str().or(opt["label"].as_str()).unwrap_or_default();
            match opt["description"].as_str() {
                Some(desc) if !label.is_empty() => lines.push(format!("  • {label} — {desc}")),
                Some(desc) => lines.push(format!("  • {desc}")),
                None => lines.push(format!("  • {label}")),
            }
        }
    }
    lines.join("\n")
}
