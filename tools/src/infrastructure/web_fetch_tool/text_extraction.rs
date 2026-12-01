const ENTITIES: [(&str, char); 4] = [("&lt;", '<'), ("&gt;", '>'), ("&amp;", '&'), ("&nbsp;", ' ')];

#[derive(Default)]
struct TagState {
    is_in_tag: bool,
    is_in_script: bool,
    is_in_style: bool,
}

pub(super) struct HtmlScanner<'a> {
    html: &'a str,
    lower: &'a str,
    chars: Vec<char>,
    position: usize,
    tags: TagState,
    result: String,
    is_after_whitespace: bool,
}

impl<'a> HtmlScanner<'a> {
    pub(super) fn new(html: &'a str, lower: &'a str) -> Self {
        Self {
            html,
            lower,
            chars: html.chars().collect(),
            position: 0,
            tags: TagState::default(),
            result: String::with_capacity(html.len()),
            is_after_whitespace: false,
        }
    }

    pub(super) fn into_text(mut self) -> String {
        while self.position < self.chars.len() {
            self.read_next_char();
        }
        self.result
    }

    fn read_next_char(&mut self) {
        let current = self.chars[self.position];
        if !self.tags.is_in_tag && current == '<' {
            self.read_tag_start();
            return;
        }
        if self.tags.is_in_tag {
            if current == '>' {
                self.tags.is_in_tag = false;
            }
            self.position += 1;
            return;
        }
        if self.tags.is_in_script || self.tags.is_in_style {
            self.position += 1;
            return;
        }
        if current == '&'
            && let Some((decoded, width)) = self.find_entity()
        {
            self.result.push(decoded);
            self.is_after_whitespace = decoded == ' ';
            self.position += width;
            return;
        }
        self.push_text_char(current);
    }

    fn read_tag_start(&mut self) {
        let start = self.position;
        let len = self.chars.len();
        if start + 7 < len && &self.lower[start..start + 7] == "<script" {
            self.tags.is_in_script = true;
        }
        if start + 6 < len && &self.lower[start..start + 6] == "<style" {
            self.tags.is_in_style = true;
        }
        if self.tags.is_in_script && start + 9 <= len && &self.lower[start..start + 9] == "</script>" {
            self.tags.is_in_script = false;
            self.position += 9;
            return;
        }
        if self.tags.is_in_style && start + 8 <= len && &self.lower[start..start + 8] == "</style>" {
            self.tags.is_in_style = false;
            self.position += 8;
            return;
        }
        self.tags.is_in_tag = true;
        self.position += 1;
    }

    fn find_entity(&self) -> Option<(char, usize)> {
        let start = self.position;
        let len = self.chars.len();
        ENTITIES
            .iter()
            .find(|(entity, _)| start + entity.len() < len && &self.html[start..start + entity.len()] == *entity)
            .map(|(entity, decoded)| (*decoded, entity.len()))
    }

    fn push_text_char(&mut self, current: char) {
        if current.is_whitespace() {
            if !self.is_after_whitespace {
                self.result.push(' ');
                self.is_after_whitespace = true;
            }
        } else {
            self.result.push(current);
            self.is_after_whitespace = false;
        }
        self.position += 1;
    }
}
