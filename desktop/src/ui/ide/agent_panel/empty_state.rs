use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::ask;
use crate::state::chat::ChatState;
use crate::state::ide::{EditorContext, IdeState, extract_name};
use crate::ui::theme::{self, Palette};

const EMPTY_MARK_SIZE: f32 = 48.;

fn list_suggestions(context: Option<&EditorContext>) -> Vec<String> {
    match context {
        None => vec![
            "Give me a tour of this project".into(),
            "Where should I start reading?".into(),
            "Find likely bugs".into(),
            "What changed recently?".into(),
        ],
        Some(context) if !context.text.trim().is_empty() => vec![
            "Explain this code".into(),
            "Find bugs in this selection".into(),
            "Refactor this to be clearer".into(),
            "Write tests for this".into(),
        ],
        Some(context) => {
            let name = extract_name(&context.path);
            vec![
                format!("Explain {name}"),
                format!("Find bugs in {name}"),
                format!("Write tests for {name}"),
                format!("How is {name} used?"),
            ]
        }
    }
}

fn render_hint(name: Option<&str>, palette: Palette) -> impl IntoElement {
    div()
        .text_sm()
        .text_center()
        .text_color(palette.secondary)
        .child(match name {
            Some(name) => format!("It can see {name}. Select code and press ⌘L to ask about just that part."),
            None => "Open a file or select code, then press ⌘L to ask about it.".to_string(),
        })
}

pub(super) fn render_agent_empty(ide: &Entity<IdeState>, chat: &Entity<ChatState>, cx: &mut App) -> AnyElement {
    let palette = *theme::get_palette(cx);
    let context = ide.read(cx).build_editor_context(cx);
    let name = context.as_ref().map(|context| extract_name(&context.path).to_string());
    v_flex()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_3()
        .px_6()
        .child(crate::ui::brand::render_mark(EMPTY_MARK_SIZE))
        .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child("Ask Stynx about your code"))
        .child(render_hint(name.as_deref(), palette))
        .child(v_flex().w_full().gap_1().children(list_suggestions(context.as_ref()).into_iter().map(|text| {
            let ide = ide.clone();
            let chat = chat.clone();
            let prompt = text.clone();
            h_flex()
                .id(SharedString::from(format!("suggestion-{text}")))
                .gap_2()
                .px_3()
                .py_2()
                .rounded(px(10.))
                .bg(palette.panel)
                .border_1()
                .border_color(palette.panel_edge)
                .cursor_pointer()
                .hover(move |style| style.bg(palette.hover))
                .on_click(move |_, _, cx| ask(&ide, &chat, Some(prompt.clone()), cx))
                .child(div().flex_1().text_sm().child(text))
                .child(Icon::new(IconName::ArrowRight).xsmall().text_color(palette.secondary))
        })))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_suggestions_follow_the_editor_context() {
        assert_eq!(list_suggestions(None)[0], "Give me a tour of this project");
        let file = EditorContext { path: "src/lib.rs".into(), text: String::new(), start_line: 1, end_line: 1, line: 1 };
        assert_eq!(list_suggestions(Some(&file))[0], "Explain lib.rs");
        let selection = EditorContext { text: "x".into(), ..file };
        assert_eq!(list_suggestions(Some(&selection))[0], "Explain this code");
    }
}
