use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, img, prelude::FluentBuilder as _,
    px, StyledImage as _,
};

use crate::ui::theme;

use super::Composer;

impl Composer {
    fn render_mentions(&self, suggestions: &[String], cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let mono = cx.theme().mono_font_family.clone();
        let selected = self.mention_index.min(suggestions.len().saturating_sub(1));
        v_flex()
            .p_1()
            .gap_0p5()
            .border_b_1()
            .border_color(palette.separator)
            .children(suggestions.iter().enumerate().map(|(index, path)| {
                let apply_path = path.clone();
                h_flex()
                    .id(SharedString::from(format!("mention-{path}")))
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(index == selected, |row| row.bg(palette.accent_soft))
                    .hover(move |style| style.bg(palette.hover))
                    .on_click(cx.listener(move |this, _, window, cx| this.apply_mention(&apply_path, window, cx)))
                    .child(Icon::new(IconName::File).xsmall().text_color(palette.secondary))
                    .child(div().text_xs().font_family(mono.clone()).truncate().child(path.clone()))
            }))
    }

    fn render_attachments(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let attachments = self.chat.read(cx).attachments().to_vec();
        if attachments.is_empty() {
            return None;
        }
        let palette = *theme::get_palette(cx);
        Some(h_flex().gap_2().px_3().pt_3().children(attachments.into_iter().map(|attachment| {
            let chat = self.chat.clone();
            let id = attachment.id;
            div()
                .relative()
                .size(px(56.))
                .rounded(px(10.))
                .overflow_hidden()
                .border_1()
                .border_color(palette.separator)
                .child(img(attachment.image.clone()).size_full().object_fit(gpui_kit::ObjectFit::Cover))
                .child(
                    div().absolute().top_0p5().right_0p5().child(
                        Button::new(SharedString::from(format!("remove-image-{id}")))
                            .xsmall()
                            .icon(IconName::CircleX)
                            .ghost()
                            .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.remove_attachment(id, cx))),
                    ),
                )
        })))
    }

    fn render_stop_button(&self) -> Button {
        let chat = self.chat.clone();
        Button::new("stop")
            .icon(IconName::CircleStop)
            .danger()
            .rounded(gpui_kit::component::button::ButtonRounded::Large)
            .tooltip("Stop")
            .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.cancel(cx)))
    }

    fn render_send_button(can_send: bool, cx: &mut Context<Self>) -> Button {
        Button::new("send")
            .icon(IconName::ArrowUp)
            .primary()
            .disabled(!can_send)
            .tooltip("Send")
            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
    }

    fn render_footer(&self, send: Button) -> impl IntoElement {
        h_flex()
            .px_2()
            .pb_2()
            .gap_1()
            .child({
                let chat = self.chat.clone();
                Button::new("attach")
                    .ghost()
                    .small()
                    .icon(IconName::Paperclip)
                    .tooltip("Attach image")
                    .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.pick_images(cx)))
            })
            .child(div().flex_1())
            .child(send)
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let chat = self.chat.read(cx);
        let streaming = chat.is_streaming();
        let has_attachments = !chat.attachments().is_empty();
        let has_text = !self.input.read(cx).value().trim().is_empty();
        let can_send = !streaming && (has_text || has_attachments);
        let suggestions = self.list_suggestions(cx);
        let above = self.find_active_hooks(cx).cloned().map(|hooks| (hooks.above)(window, cx));

        let send = if streaming { self.render_stop_button() } else { Self::render_send_button(can_send, cx) };

        v_flex()
            .id("composer")
            .key_context("Composer")
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_paste))
            .w_full()
            .rounded(px(18.))
            .bg(palette.panel)
            .border_1()
            .border_color(palette.panel_edge)
            .shadow_md()
            .overflow_hidden()
            .when(!suggestions.is_empty(), |composer| composer.child(self.render_mentions(&suggestions, cx)))
            .children(self.render_attachments(cx))
            .children(above)
            .child(
                div()
                    .px_3()
                    .pt_3()
                    .child(Textarea::new(&self.input).appearance(false).bg(palette.panel)),
            )
            .child(self.render_footer(send))
    }
}
