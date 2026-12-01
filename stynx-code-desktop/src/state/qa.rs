use serde::Deserialize;

const MARKER: &str = "@@QA@@";

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct QaQuestion {
    #[serde(default)]
    pub header: String,
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub multi_select: bool,
    #[serde(default)]
    pub options: Vec<QaOption>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct QaOption {
    pub label: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Deserialize)]
struct Envelope {
    #[serde(default)]
    questions: Vec<QaQuestion>,
}

/// The ask-user tool wraps multiple-choice questions in a `@@QA@@` JSON
/// envelope; plain questions come through as text.
pub fn parse(raw: &str) -> Option<Vec<QaQuestion>> {
    let body = raw.strip_prefix(MARKER)?;
    let envelope: Envelope = serde_json::from_str(body).ok()?;
    (!envelope.questions.is_empty()).then_some(envelope.questions)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_envelope_and_rejects_plain_text() {
        let raw = r#"@@QA@@{"questions":[{"header":"Db","question":"Which?","multiSelect":true,"options":[{"label":"pg"}]}]}"#;
        let questions = super::parse(raw).unwrap();
        assert!(questions[0].multi_select);
        assert_eq!(questions[0].options[0].label, "pg");
        assert!(super::parse("What now?").is_none());
    }
}
