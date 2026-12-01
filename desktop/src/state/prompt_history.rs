#[derive(Default)]
pub struct PromptHistory {
    entries: Vec<String>,
    cursor: Option<usize>,
}

impl PromptHistory {
    pub fn append(&mut self, text: &str) {
        if self.entries.last().map(String::as_str) != Some(text) {
            self.entries.push(text.to_string());
        }
        self.cursor = None;
    }

    pub fn select_previous(&mut self, current: &str) -> Option<String> {
        if self.entries.is_empty() {
            return None;
        }
        let index = match self.cursor {
            None if !current.is_empty() => return None,
            None => self.entries.len() - 1,
            Some(cursor) => cursor.saturating_sub(1),
        };
        self.cursor = Some(index);
        Some(self.entries[index].clone())
    }

    pub fn select_next(&mut self) -> Option<String> {
        let next = self.cursor? + 1;
        if next >= self.entries.len() {
            self.cursor = None;
            return Some(String::new());
        }
        self.cursor = Some(next);
        Some(self.entries[next].clone())
    }
}

#[cfg(test)]
mod tests {
    use super::PromptHistory;

    #[test]
    fn test_walks_back_and_forth() {
        let mut history = PromptHistory::default();
        history.append("one");
        history.append("two");
        assert_eq!(history.select_previous("draft"), None);
        assert_eq!(history.select_previous("").as_deref(), Some("two"));
        assert_eq!(history.select_previous("two").as_deref(), Some("one"));
        assert_eq!(history.select_next().as_deref(), Some("two"));
        assert_eq!(history.select_next().as_deref(), Some(""));
        assert_eq!(history.select_next(), None);
    }
}
