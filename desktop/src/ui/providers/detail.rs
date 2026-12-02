use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
    prelude::FluentBuilder as _,
};
use stynx_agent::{KeySource, ProviderStatus};
use stynx_providers::catalog::ProviderKind;

use super::monogram::render_monogram;
use super::{Feedback, Probe, ProviderDialog};
use crate::application::providers::can_disconnect;
use super::fields::render_endpoint_section;
use crate::ui::theme::{self, Palette};

const HEADER_TILE_SIZE: f32 = 52.;

impl ProviderDialog {
    pub(super) fn render_detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = *theme::get_palette(cx);
        let Some(status) = self.selected_status().cloned() else {
            return v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(palette.secondary)
                .child("Loading providers…")
                .into_any_element();
        };
        let is_main = self.find_main_label(cx).is_some_and(|main| main.eq_ignore_ascii_case(status.spec.id));
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                v_flex()
                    .id("provider-detail")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .px_6()
                    .py_5()
                    .gap_5()
                    .child(render_header(&status, is_main, palette))
                    .children(self.render_key_section(&status, cx))
                    .children(self.render_enabled_section(&status, cx))
                    .children(render_endpoint_section(&self.base_url, &status, palette))
                    .child(self.render_model_section(&status, cx))
                    .child(self.render_probe(&status, cx)),
            )
            .child(self.render_footer(&status, cx))
            .into_any_element()
    }

    fn render_probe(&self, status: &ProviderStatus, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let is_running = matches!(self.probe, Probe::Running);
        let uses_login = status.key_source == KeySource::ClaudeLogin && self.api_key.read(cx).value().trim().is_empty();
        let result = match &self.probe {
            Probe::Idle if uses_login => render_note(IconName::Info, "A Claude login cannot list models here.", palette.secondary),
            Probe::Idle => render_note(IconName::Info, "Lists the models of the provider to check the key and the URL.", palette.secondary),
            Probe::Running => render_note(IconName::LoaderCircle, "Connecting…", palette.secondary),
            Probe::Passed { count } => render_note(IconName::CircleCheck, &format!("Connected. Found {count} models."), palette.green),
            Probe::Failed { message } => render_note(IconName::CircleAlert, message, palette.red),
        };
        h_flex()
            .items_start()
            .gap_3()
            .child(
                Button::new("provider-test")
                    .outline()
                    .small()
                    .icon(IconName::PlugZap)
                    .label("Test connection")
                    .loading(is_running)
                    .disabled(is_running || uses_login)
                    .on_click(cx.listener(|this, _, _, cx| this.test_connection(cx))),
            )
            .child(div().flex_1().min_w_0().pt_1().child(result))
    }

    fn render_footer(&self, status: &ProviderStatus, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let is_main = self.find_main_label(cx).is_some_and(|main| main.eq_ignore_ascii_case(status.spec.id));
        let feedback = self.feedback.as_ref().map(|feedback| match feedback {
            Feedback::Done(text) => render_note(IconName::Check, text, palette.green),
            Feedback::Failed(text) => render_note(IconName::TriangleAlert, text, palette.red),
        });
        h_flex()
            .gap_2()
            .px_6()
            .py_3()
            .border_t_1()
            .border_color(palette.separator)
            .bg(palette.panel)
            .when(can_disconnect(status), |footer| footer.child(render_disconnect_button(cx)))
            .child(div().flex_1().min_w_0().children(feedback))
            .child(
                Button::new("provider-main")
                    .outline()
                    .small()
                    .icon(IconName::Crown)
                    .label(if is_main { "Main agent" } else { "Use as main agent" })
                    .disabled(is_main || !status.is_connected)
                    .on_click(cx.listener(|this, _, _, cx| this.select_as_main(cx))),
            )
            .child(
                Button::new("provider-save")
                    .primary()
                    .small()
                    .label(if self.is_busy { "Saving…" } else { "Save" })
                    .loading(self.is_busy)
                    .disabled(self.is_busy)
                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
            )
    }
}

fn render_disconnect_button(cx: &mut Context<ProviderDialog>) -> impl IntoElement {
    Button::new("provider-disconnect")
        .ghost()
        .small()
        .icon(IconName::Unplug)
        .label("Disconnect")
        .on_click(cx.listener(|this, _, window, cx| this.confirm_disconnect(window, cx)))
}

fn render_header(status: &ProviderStatus, is_main: bool, palette: Palette) -> impl IntoElement {
    let spec = status.spec;
    let state = if status.is_connected {
        Tag::success().small().rounded_full().child("Connected")
    } else {
        Tag::secondary().small().rounded_full().child("Not connected")
    };
    h_flex()
        .gap_4()
        .child(render_monogram(spec.id, HEADER_TILE_SIZE))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .child(div().text_xl().font_weight(FontWeight::BOLD).child(spec.label))
                        .child(state)
                        .when(is_main, |row| row.child(Tag::primary().small().rounded_full().child("Main agent"))),
                )
                .child(div().text_sm().text_color(palette.secondary).child(spec.summary))
                .child(div().text_xs().text_color(palette.tertiary).child(format_kind(status))),
        )
}

fn format_kind(status: &ProviderStatus) -> String {
    let kind = match status.spec.kind {
        ProviderKind::Lab => "Model lab",
        ProviderKind::Host => "Inference host",
        ProviderKind::Local => "Local server",
    };
    let protocol = if status.spec.is_native() { "native Anthropic API" } else { "OpenAI-compatible API" };
    format!("{kind} · {protocol} · id \"{}\"", status.spec.id)
}

pub(super) fn render_note(icon: IconName, text: &str, color: gpui_kit::Hsla) -> AnyElement {
    h_flex()
        .items_start()
        .gap_1p5()
        .text_xs()
        .text_color(color)
        .child(Icon::new(icon).xsmall().mt_0p5())
        .child(div().flex_1().min_w_0().child(text.to_string()))
        .into_any_element()
}
