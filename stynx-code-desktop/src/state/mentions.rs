const MAX_SUGGESTIONS: usize = 8;

/// The partial path after the last `@` at a word start, if the caret is
/// still inside that mention.
pub fn current(text: &str) -> Option<&str> {
    let at = text.rfind('@')?;
    let after = &text[at + 1..];
    if after.contains(char::is_whitespace) {
        return None;
    }
    if at > 0 && !text[..at].ends_with(char::is_whitespace) {
        return None;
    }
    Some(after)
}

pub fn suggestions<'a>(index: &'a [String], query: &str) -> Vec<&'a String> {
    let query = query.to_lowercase();
    index
        .iter()
        .filter(|path| query.is_empty() || path.to_lowercase().contains(&query))
        .take(MAX_SUGGESTIONS)
        .collect()
}

pub fn apply(text: &str, path: &str) -> String {
    match text.rfind('@') {
        Some(at) => format!("{}@{} ", &text[..at], path),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_mentions_only_at_word_starts() {
        assert_eq!(current("look at @src/ma"), Some("src/ma"));
        assert_eq!(current("@"), Some(""));
        assert_eq!(current("mail me@host"), None);
        assert_eq!(current("@done now"), None);
        assert_eq!(apply("see @sr", "src/main.rs"), "see @src/main.rs ");
    }
}
