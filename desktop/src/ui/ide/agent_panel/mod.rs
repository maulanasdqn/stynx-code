mod empty_state;
mod header;

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};

use crate::state::app_state::AppState;
use crate::state::chat::ChatState;
use crate::state::ide::{IdeState, build_context, extract_name};
use crate::ui::TooltipText as _;
use crate::ui::chat::ChatView;
use crate::ui::chat::composer::AgentHooks;
use crate::ui::theme;
use empty_state::render_agent_empty;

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
                context: Rc::new(move |cx| context_ide.read(cx).build_agent_context(cx)),
                above: Rc::new(move |_, cx| render_context_chip(&chip_ide, cx)),
                placeholder: Rc::new(move |cx| {
                    match placeholder_ide.read(cx).build_editor_context(cx) {
                        Some(context) => format!("Ask Stynx about {}…", extract_name(&context.path)).into(),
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
                view.set_agent_empty(Box::new(move |_, cx| render_agent_empty(&ide, &panel_chat, cx)));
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

    pub fn ask(&mut self, prompt: Option<String>, _window: &mut Window, cx: &mut Context<Self>) {
        ask(&self.ide, &self.chat, prompt, cx);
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

fn render_context_chip(ide: &Entity<IdeState>, cx: &mut App) -> AnyElement {
    let palette = *theme::get_palette(cx);
    let state = ide.read(cx);
    let Some(context) = state.build_editor_context(cx) else { return div().into_any_element() };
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
            .with_tooltip(format!("Stynx will see this {}", if has_selection { "selection" } else { "file" }))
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

impl Render for AgentPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        v_flex()
            .size_full()
            .rounded(px(14.))
            .bg(palette.agent_surface)
            .border_1()
            .border_color(palette.agent_edge)
            .overflow_hidden()
            .child(self.render_header(palette, cx))
            .child(div().flex_1().min_h_0().flex().child(self.chat_view.clone()))
    }
}
