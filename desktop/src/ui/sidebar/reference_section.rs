use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use crate::state::references::Reference;
use crate::ui::TooltipText as _;
use crate::ui::theme::Palette;

use super::{SidebarView, render_empty_note, render_row, render_section};

impl SidebarView {
    pub(super) fn render_references_section(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let docs = self.chat.read(cx).references().to_vec();
        let add = {
            let chat = self.chat.clone();
            render_row("ref-add", palette)
                .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.pick_references(cx)))
                .child(Icon::new(IconName::FilePlus).small().text_color(palette.accent))
                .child("Add reference")
        };
        let rows = docs.iter().map(|doc| self.render_reference_row(doc, palette));
        render_section("References", palette)
            .child(add)
            .children(rows)
            .when(docs.is_empty(), |section| section.child(render_empty_note("No reference documents", palette)))
    }

    fn render_reference_row(&self, doc: &Reference, palette: Palette) -> AnyElement {
        let chat = self.chat.clone();
        let id = doc.id;
        let has_text = !doc.text.is_empty();
        h_flex()
            .id(SharedString::from(format!("ref-{id}")))
            .gap_2()
            .px_2()
            .py_1()
            .rounded(px(8.))
            .with_tooltip(doc.path.clone())
            .child(Icon::new(get_reference_icon(&doc.name)).small().text_color(if has_text {
                palette.accent
            } else {
                palette.secondary
            }))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(doc.name.clone()))
                    .child(div().text_xs().text_color(palette.secondary).child(if has_text {
                        "reference"
                    } else {
                        "no text extracted"
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("ref-remove-{id}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::CircleX)
                    .tooltip("Remove")
                    .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.remove_reference(id, cx))),
            )
            .into_any_element()
    }
}

fn get_reference_icon(name: &str) -> IconName {
    match name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "pdf" => IconName::FileText,
        "md" | "txt" => IconName::FileType,
        "doc" | "docx" => IconName::FileText,
        _ => IconName::File,
    }
}
