use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, div, px,
};

use crate::ui::theme;

use super::ChatView;

impl ChatView {
    pub(super) fn render_queue(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let queue = self.chat.read(cx).queue().to_vec();
        if queue.is_empty() {
            return None;
        }
        let palette = *theme::get_palette(cx);
        Some(
            v_flex()
                .mx_4()
                .mb_2()
                .p_2()
                .gap_1()
                .rounded(px(14.))
                .bg(palette.panel)
                .border_1()
                .border_color(palette.panel_edge)
                .child(
                    h_flex()
                        .gap_2()
                        .px_1()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.secondary)
                        .child("Queue")
                        .child(
                            div()
                                .px_1p5()
                                .rounded_full()
                                .bg(palette.accent_soft)
                                .text_color(palette.accent)
                                .child(queue.len().to_string()),
                        ),
                )
                .children(queue.iter().enumerate().map(|(index, queued)| {
                    let chat = self.chat.clone();
                    let text = if queued.text.is_empty() { "(image)".to_string() } else { queued.text.clone() };
                    h_flex()
                        .gap_2()
                        .px_1()
                        .child(div().flex_1().min_w_0().text_sm().truncate().child(text))
                        .child(
                            Button::new(SharedString::from(format!("dequeue-{index}")))
                                .ghost()
                                .xsmall()
                                .icon(IconName::X)
                                .tooltip("Remove")
                                .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.remove_queued_message(index, cx))),
                        )
                })),
        )
    }
}
