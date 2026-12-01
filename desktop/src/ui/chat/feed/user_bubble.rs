use gpui_kit::assets::IconName;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, IntoElement, ParentElement as _, SharedString, Styled as _, div, img,
    prelude::FluentBuilder as _, px, StyledImage as _,
};

use crate::state::chat::Attachment;
use crate::ui::theme::Palette;

pub(super) fn render_user_bubble(
    id: u64,
    text: &str,
    images: &[crate::state::chat::Attachment],
    reference_count: usize,
    context: Option<&str>,
    palette: Palette,
    cx: &App,
) -> AnyElement {
    let mono = cx.theme().mono_font_family.clone();
    h_flex()
        .w_full()
        .justify_end()
        .child(
            v_flex()
                .items_end()
                .gap_1()
                .max_w(gpui_kit::relative(0.78))
                .when(!images.is_empty(), |column| column.child(render_images(images)))
                .when(!text.is_empty(), |column| column.child(render_text_bubble(id, text, palette)))
                .when_some(context, |column, context| {
                    column.child(render_context_line(context, &mono, palette))
                })
                .when(reference_count > 0, |column| {
                    column.child(render_reference_count(reference_count, palette))
                }),
        )
        .into_any_element()
}

fn render_images(images: &[Attachment]) -> impl IntoElement {
    h_flex().gap_2().flex_wrap().justify_end().children(images.iter().map(|image| {
        div()
            .size(px(120.))
            .rounded(px(12.))
            .overflow_hidden()
            .child(img(image.image.clone()).size_full().object_fit(gpui_kit::ObjectFit::Cover))
    }))
}

fn render_text_bubble(id: u64, text: &str, palette: Palette) -> impl IntoElement {
    div()
        .px_3()
        .py_2()
        .rounded(px(16.))
        .bg(palette.user_bubble)
        .text_color(palette.user_bubble_text)
        .child(
            TextView::markdown(SharedString::from(format!("user-{id}")), text.to_string())
                .selectable(true),
        )
}

fn render_context_line(context: &str, mono: &SharedString, palette: Palette) -> impl IntoElement {
    h_flex()
        .gap_1()
        .text_xs()
        .text_color(palette.secondary)
        .child(Icon::new(IconName::TextCursor).xsmall())
        .child(div().font_family(mono.clone()).child(context.to_string()))
}

fn render_reference_count(reference_count: usize, palette: Palette) -> impl IntoElement {
    h_flex()
        .gap_1()
        .text_xs()
        .text_color(palette.secondary)
        .child(Icon::new(IconName::FilePlus).xsmall())
        .child(format!(
            "{reference_count} reference{}",
            if reference_count == 1 { "" } else { "s" }
        ))
}
