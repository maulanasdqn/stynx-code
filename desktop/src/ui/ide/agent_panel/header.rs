use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use super::AgentPanel;
use crate::state::app_state::ViewMode;
use crate::ui::theme::Palette;

const HEADER_MARK_SIZE: f32 = 20.;

impl AgentPanel {
    pub(super) fn render_header(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let streaming = self.chat.read(cx).is_streaming();
        let model = app
            .session_settings()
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
            .child(crate::ui::brand::render_mark(HEADER_MARK_SIZE))
            .child(render_title(model, palette))
            .child(render_status(streaming, status, palette))
            .child(self.render_new_button(streaming))
            .child(self.render_expand_button())
            .child(self.render_hide_button())
    }

    fn render_new_button(&self, is_streaming: bool) -> impl IntoElement {
        let chat = self.chat.clone();
        Button::new("agent-new")
            .ghost()
            .xsmall()
            .icon(IconName::SquarePen)
            .tooltip("New conversation")
            .disabled(is_streaming)
            .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.start_new_session(cx)))
    }

    fn render_expand_button(&self) -> impl IntoElement {
        let app = self.app.clone();
        Button::new("agent-expand")
            .ghost()
            .xsmall()
            .icon(IconName::Maximize2)
            .tooltip("Open in Chat mode")
            .on_click(move |_, _, cx| app.update(cx, |app, cx| app.set_view_mode(ViewMode::Chat, cx)))
    }

    fn render_hide_button(&self) -> impl IntoElement {
        let ide = self.ide.clone();
        Button::new("agent-hide")
            .ghost()
            .xsmall()
            .icon(IconName::X)
            .tooltip("Hide agent")
            .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.set_agent_visible(false, cx)))
    }
}

fn render_title(model: String, palette: Palette) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Stynx Agent"))
        .child(div().text_xs().text_color(palette.secondary).truncate().child(model))
}

fn render_status(is_streaming: bool, status: String, palette: Palette) -> impl IntoElement {
    h_flex()
        .gap_1()
        .max_w(px(140.))
        .text_xs()
        .text_color(palette.secondary)
        .map(|row| {
            if is_streaming {
                row.child(Spinner::new().xsmall())
            } else {
                row.child(div().size(px(6.)).rounded_full().bg(palette.green))
            }
        })
        .child(div().truncate().child(status))
}
