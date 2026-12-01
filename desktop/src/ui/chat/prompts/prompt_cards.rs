use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use stynx_agent::permission::PromptChoice;

use crate::ui::actions::{AllowOnce, DenyPermission};
use crate::ui::theme::Palette;

use super::PromptsView;

impl PromptsView {
    pub(super) fn render_permission(&self, tool_name: String, description: String, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mono = cx.theme().mono_font_family.clone();
        v_flex()
            .id("permission-card")
            .key_context("PermissionCard")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &AllowOnce, _, cx| this.respond_permission(PromptChoice::AllowOnce, cx)))
            .on_action(cx.listener(|this, _: &DenyPermission, _, cx| this.respond_permission(PromptChoice::Deny, cx)))
            .gap_2()
            .p_4()
            .rounded(px(16.))
            .bg(palette.panel)
            .border_1()
            .border_color(palette.orange.opacity(0.45))
            .child(
                h_flex()
                    .gap_1()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Icon::new(IconName::ShieldCheck).small().text_color(palette.orange))
                    .child("Permission required"),
            )
            .child(div().text_sm().font_family(mono).child(tool_name))
            .when(!description.is_empty(), |card| {
                card.child(
                    div()
                        .max_h(px(240.))
                        .id("permission-description")
                        .overflow_y_scroll()
                        .text_sm()
                        .child(TextView::markdown("permission-md", description).selectable(true)),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("perm-deny")
                            .label("Deny")
                            .on_click(cx.listener(|this, _, _, cx| this.respond_permission(PromptChoice::Deny, cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("perm-always")
                            .label("Allow Always")
                            .on_click(cx.listener(|this, _, _, cx| this.respond_permission(PromptChoice::AllowAlways, cx))),
                    )
                    .child(
                        Button::new("perm-once")
                            .primary()
                            .label("Allow Once")
                            .on_click(cx.listener(|this, _, _, cx| this.respond_permission(PromptChoice::AllowOnce, cx))),
                    ),
            )
    }

    pub(super) fn render_question(&self, question: String, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let has_text = !self.answer.read(cx).value().trim().is_empty();
        let answer = self.answer.clone();
        v_flex()
            .gap_3()
            .p_4()
            .rounded(px(16.))
            .bg(palette.panel)
            .border_1()
            .border_color(palette.accent.opacity(0.35))
            .child(
                h_flex()
                    .gap_1()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Icon::new(IconName::MessageCircleQuestionMark).small().text_color(palette.accent))
                    .child("Stynx asks"),
            )
            .child(div().text_sm().child(TextView::markdown("question-md", question).selectable(true)))
            .child(Input::new(&self.answer))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("question-cancel")
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.chat.update(cx, |chat, cx| chat.respond_question(None, cx))
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("question-send")
                            .primary()
                            .label("Send")
                            .disabled(!has_text)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let text = answer.read(cx).value().to_string();
                                this.chat.update(cx, |chat, cx| chat.respond_question(Some(text), cx))
                            })),
                    ),
            )
    }
}
