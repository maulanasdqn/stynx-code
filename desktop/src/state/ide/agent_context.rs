use crate::state::chat::MessageContext;

use super::{IdeState, detect_language, extract_name};

const MAX_SELECTION: usize = 12_000;

#[derive(Clone, Debug, PartialEq)]
pub struct EditorContext {
    pub path: String,
    pub text: String,
    pub start_line: u32,
    pub end_line: u32,
    pub line: u32,
}

impl IdeState {
    pub fn build_editor_context(&self, cx: &gpui_kit::App) -> Option<EditorContext> {
        let tab = self.active_tab()?;
        let document = tab.document()?;
        let editor = document.editor.read(cx);
        let range = editor.selected_range();
        let text = editor.text();
        let start = gpui_kit::component::input::RopeExt::offset_to_position(text, range.start);
        let end = gpui_kit::component::input::RopeExt::offset_to_position(text, range.end);
        let selected = if range.is_empty() { String::new() } else { editor.selected_value().to_string() };
        Some(EditorContext {
            path: tab.path.clone(),
            text: selected,
            start_line: start.line + 1,
            end_line: end.line + 1,
            line: editor.cursor_position().line + 1,
        })
    }

    pub fn build_agent_context(&self, cx: &gpui_kit::App) -> Option<MessageContext> {
        if !self.include_context {
            return None;
        }
        self.build_editor_context(cx).map(|context| build_context(&context))
    }
}

pub fn build_context(context: &EditorContext) -> MessageContext {
    let name = extract_name(&context.path);
    let has_selection = !context.text.trim().is_empty();
    let label = if has_selection {
        if context.start_line == context.end_line {
            format!("{name} · L{}", context.start_line)
        } else {
            format!("{name} · L{}–{}", context.start_line, context.end_line)
        }
    } else {
        name.to_string()
    };
    let mut prompt = format!("[Context: the user is working in `{}`", context.path);
    if has_selection {
        let fence = detect_language(&context.path);
        let fence = if fence == "text" { "" } else { fence };
        let code = if context.text.chars().count() > MAX_SELECTION {
            format!("{}\n…(truncated)", context.text.chars().take(MAX_SELECTION).collect::<String>())
        } else {
            context.text.clone()
        };
        prompt.push_str(&format!(
            " and selected lines {}–{}:]\n```{fence}\n{code}\n```",
            context.start_line, context.end_line
        ));
    } else {
        prompt.push_str(&format!(", cursor at line {}.]", context.line));
    }
    MessageContext { label, prompt }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_describes_selection_or_caret() {
        let caret = EditorContext { path: "src/a.rs".into(), text: String::new(), start_line: 3, end_line: 3, line: 3 };
        let built = build_context(&caret);
        assert_eq!(built.label, "a.rs");
        assert!(built.prompt.ends_with("cursor at line 3.]"));

        let selection = EditorContext { text: "fn x() {}".into(), end_line: 5, ..caret };
        let built = build_context(&selection);
        assert_eq!(built.label, "a.rs · L3–5");
        assert!(built.prompt.contains("```rust\nfn x() {}\n```"));
    }
}
