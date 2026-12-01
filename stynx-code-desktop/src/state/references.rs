use std::sync::LazyLock;

use regex::Regex;

pub const MAX_CHARS: usize = 60_000;

#[derive(Clone, Debug)]
pub struct Reference {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub text: String,
}

const INTRO: &str = "The user attached the following reference document(s). Treat their content as authoritative context for this and following requests.";

/// Prepends the attached reference documents to `text`.
pub fn inject(references: &[Reference], text: &str) -> String {
    let blocks = references
        .iter()
        .map(|doc| {
            let body = if doc.text.is_empty() {
                format!("(no extractable text — {})", doc.path)
            } else {
                doc.text.clone()
            };
            format!("## {}\n{}", doc.name, body)
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    format!("{INTRO}\n\n<reference_documents>\n{blocks}\n</reference_documents>\n\n{text}")
}

pub fn looks_binary(text: &str) -> bool {
    text.contains('\u{FFFD}') || text.contains('\0')
}

pub fn is_url(text: &str) -> bool {
    static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://\S+$").unwrap());
    URL.is_match(text.trim())
}

pub fn truncate(text: &str) -> String {
    text.chars().take(MAX_CHARS).collect()
}

pub fn strip_html(html: &str) -> String {
    static SCRIPT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?is)<script[^>]*>.*?</script>").unwrap());
    static STYLE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?is)<style[^>]*>.*?</style>").unwrap());
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
    static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+").unwrap());
    static BLANKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n{3,}").unwrap());

    let text = SCRIPT.replace_all(html, " ");
    let text = STYLE.replace_all(&text, " ");
    let text = TAG.replace_all(&text, " ");
    let text = text
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#39;", "'")
        .replace("&quot;", "\"");
    let text = SPACES.replace_all(&text, " ");
    BLANKS.replace_all(&text, "\n\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_markup_and_scripts() {
        let html = "<html><script>x()</script><p>Hello &amp; <b>bye</b></p></html>";
        assert_eq!(strip_html(html), "Hello & bye");
    }

    #[test]
    fn injects_documents_before_the_prompt() {
        let docs = [Reference { id: 1, name: "a.md".into(), path: "/a.md".into(), text: "body".into() }];
        let out = inject(&docs, "question");
        assert!(out.contains("## a.md\nbody"));
        assert!(out.ends_with("</reference_documents>\n\nquestion"));
    }
}
