use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::state::app_state::{AppState, ViewMode};
use crate::state::chat::ChatState;
use crate::state::ide::{EditorContext, IdeState, build_context, name_of};
use crate::ui::TooltipText as _;
use crate::ui::chat::ChatView;
use crate::ui::chat::composer::AgentHooks;
use crate::ui::theme::{self, Palette};

/// The Stynx agent docked beside the editor. It shows the shared transcript
/// and sends the editor selection (or open file) along with each message.
pub struct AgentPanel {
    app: Entity<AppState>,
    chat: Entity<ChatState>,
    ide: Entity<IdeState>,
    chat_view: Entity<ChatView>,
    _subscriptions: Vec<Subscription>,
}

impl AgentPanel {
    pub fn new(
        app: Entity<AppState>,
        chat: Entity<ChatState>,
        ide: Entity<IdeState>,
        chat_view: Entity<ChatView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hooks = {
            let (context_ide, chip_ide, placeholder_ide) = (ide.clone(), ide.clone(), ide.clone());
            AgentHooks {
                context: Rc::new(move |cx| context_ide.read(cx).agent_context(cx)),
                above: Rc::new(move |_, cx| context_chip(&chip_ide, cx)),
                placeholder: Rc::new(move |cx| {
                    match placeholder_ide.read(cx).editor_context(cx) {
                        Some(context) => format!("Ask Stynx about {}…", name_of(&context.path)).into(),
                        None => "Ask Stynx anything about this project…".into(),
                    }
                }),
            }
        };
        let composer = chat_view.read(cx).composer().clone();
        composer.update(cx, |composer, cx| composer.set_agent_hooks(hooks, window, cx));
        {
            let ide = ide.clone();
            let panel_chat = chat.clone();
            chat_view.update(cx, |view, _| {
                view.set_agent_empty(Box::new(move |_, cx| agent_empty(&ide, &panel_chat, cx)));
            });
        }

        let subscriptions = vec![
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.observe(&chat, |_, _, cx| cx.notify()),
            cx.observe_in(&ide, window, move |this, _, window, cx| {
                let composer = this.chat_view.read(cx).composer().clone();
                composer.update(cx, |composer, cx| composer.refresh_placeholder(window, cx));
            }),
        ];
        Self { app, chat, ide, chat_view, _subscriptions: subscriptions }
    }

    /// ⌘L: shows the panel, includes the editor context and focuses the
    /// composer, optionally with `prompt` as the draft.
    pub fn ask(&mut self, prompt: Option<String>, _window: &mut Window, cx: &mut Context<Self>) {
        ask(&self.ide, &self.chat, prompt, cx);
    }

    fn header(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let streaming = self.chat.read(cx).is_streaming();
        let model = app
            .info()
            .map(|info| info.model_id.trim_start_matches("claude-").replace("[1m]", " · 1M"))
            .unwrap_or_else(|| "Starting…".into());
        let status = if streaming { app.status().to_string() } else { "Ready".into() };
        h_flex()
            .gap_2()
            .px_3()
            .h(px(44.))
            .flex_shrink_0()
            .bg(palette.agent_header)
            .border_b_1()
            .border_color(palette.agent_edge)
            .child(Icon::new(IconName::Sparkles).small().text_color(palette.accent))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Stynx Agent"))
                    .child(div().text_xs().text_color(palette.secondary).truncate().child(model)),
            )
            .child(
                h_flex()
                    .gap_1()
                    .max_w(px(140.))
                    .text_xs()
                    .text_color(palette.secondary)
                    .map(|row| {
                        if streaming {
                            row.child(Spinner::new().xsmall())
                        } else {
                            row.child(div().size(px(6.)).rounded_full().bg(palette.green))
                        }
                    })
                    .child(div().truncate().child(status)),
            )
            .child({
                let chat = self.chat.clone();
                Button::new("agent-new")
                    .ghost()
                    .xsmall()
                    .icon(IconName::SquarePen)
                    .tooltip("New conversation")
                    .disabled(streaming)
                    .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.start_new_session(cx)))
            })
            .child({
                let app = self.app.clone();
                Button::new("agent-expand")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Maximize2)
                    .tooltip("Open in Chat mode")
                    .on_click(move |_, _, cx| app.update(cx, |app, cx| app.set_view_mode(ViewMode::Chat, cx)))
            })
            .child({
                let ide = self.ide.clone();
                Button::new("agent-hide")
                    .ghost()
                    .xsmall()
                    .icon(IconName::X)
                    .tooltip("Hide agent")
                    .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.set_agent_visible(false, cx)))
            })
    }
}

fn ask(ide: &Entity<IdeState>, chat: &Entity<ChatState>, prompt: Option<String>, cx: &mut App) {
    ide.update(cx, |ide, cx| {
        ide.set_agent_visible(true, cx);
        ide.set_include_context(true, cx);
    });
    chat.update(cx, |chat, cx| {
        if let Some(prompt) = prompt {
            chat.set_draft(prompt, cx);
        }
        chat.focus_composer(cx);
    });
}

/// The chip above the composer naming what the agent will see, with a
/// toggle to leave it out.
fn context_chip(ide: &Entity<IdeState>, cx: &mut App) -> AnyElement {
    let palette = *theme::palette(cx);
    let state = ide.read(cx);
    let Some(context) = state.editor_context(cx) else { return div().into_any_element() };
    let built = build_context(&context);
    let has_selection = !context.text.trim().is_empty();
    let included = state.include_context();
    let toggle_ide = ide.clone();
    let chip = h_flex()
        .id("context-chip")
        .gap_1()
        .px_2()
        .py_0p5()
        .rounded_full()
        .text_xs()
        .cursor_pointer()
        .max_w(px(260.))
        .on_click(move |_, _, cx| toggle_ide.update(cx, |ide, cx| ide.set_include_context(!included, cx)));
    let chip = if included {
        chip.bg(palette.accent_soft)
            .text_color(palette.accent)
            .tooltip_text(format!("Stynx will see this {}", if has_selection { "selection" } else { "file" }))
            .child(Icon::new(if has_selection { IconName::TextCursor } else { IconName::FileText }).xsmall())
            .child(div().truncate().font_family(cx.theme().mono_font_family.clone()).child(built.label))
            .child(Icon::new(IconName::X).xsmall())
    } else {
        chip.border_1()
            .border_color(palette.separator)
            .text_color(palette.secondary)
            .child(Icon::new(IconName::Plus).xsmall())
            .child(div().truncate().child(format!("Add {}", built.label)))
    };
    h_flex().px_3().pt_2().child(chip).into_any_element()
}

fn suggestions(context: Option<&EditorContext>) -> Vec<String> {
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
            let name = name_of(&context.path);
            vec![
                format!("Explain {name}"),
                format!("Find bugs in {name}"),
                format!("Write tests for {name}"),
                format!("How is {name} used?"),
            ]
        }
    }
}

fn agent_empty(ide: &Entity<IdeState>, chat: &Entity<ChatState>, cx: &mut App) -> AnyElement {
    let palette = *theme::palette(cx);
    let context = ide.read(cx).editor_context(cx);
    let name = context.as_ref().map(|context| name_of(&context.path).to_string());
    v_flex()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_3()
        .px_6()
        .child(Icon::new(IconName::Sparkles).large().text_color(palette.accent))
        .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child("Ask Stynx about your code"))
        .child(
            div()
                .text_sm()
                .text_center()
                .text_color(palette.secondary)
                .child(match &name {
                    Some(name) => format!("It can see {name}. Select code and press ⌘L to ask about just that part."),
                    None => "Open a file or select code, then press ⌘L to ask about it.".to_string(),
                }),
        )
        .child(v_flex().w_full().gap_1().children(suggestions(context.as_ref()).into_iter().map(|text| {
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

impl Render for AgentPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        v_flex()
            .size_full()
            .rounded(px(14.))
            .bg(palette.agent_surface)
            .border_1()
            .border_color(palette.agent_edge)
            .overflow_hidden()
            .child(self.header(palette, cx))
            .child(div().flex_1().min_h_0().flex().child(self.chat_view.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_follow_the_editor_context() {
        assert_eq!(suggestions(None)[0], "Give me a tour of this project");
        let file = EditorContext { path: "src/lib.rs".into(), text: String::new(), start_line: 1, end_line: 1, line: 1 };
        assert_eq!(suggestions(Some(&file))[0], "Explain lib.rs");
        let selection = EditorContext { text: "x".into(), ..file };
        assert_eq!(suggestions(Some(&selection))[0], "Explain this code");
    }
}
