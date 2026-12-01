use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::state::ide::{IdeState, name_of};
use crate::ui::theme;

/// Language-server diagnostics across open files.
pub struct ProblemsPanel {
    ide: Entity<IdeState>,
    _subscription: Subscription,
}

impl ProblemsPanel {
    pub fn new(ide: Entity<IdeState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&ide, |_, _, cx| cx.notify());
        Self { ide, _subscription: subscription }
    }
}

impl Render for ProblemsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let files: Vec<(String, Vec<crate::state::ide::Diagnostic>)> = self
            .ide
            .read(cx)
            .diagnostics()
            .iter()
            .map(|(path, list)| {
                let mut list = list.clone();
                list.sort_by_key(|diagnostic| (diagnostic.severity, diagnostic.line, diagnostic.column));
                (path.clone(), list)
            })
            .collect();
        let empty = files.is_empty();

        v_flex()
            .size_full()
            .child(
                h_flex()
                    .px_3()
                    .h(px(36.))
                    .border_b_1()
                    .border_color(palette.separator)
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Problems")),
            )
            .child(
                v_flex()
                    .id("problems-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .py_1()
                    .when(empty, |list| {
                        list.child(div().px_3().py_2().text_sm().text_color(palette.secondary).child("No problems detected."))
                    })
                    .children(files.into_iter().map(|(path, list)| {
                        v_flex()
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .px_3()
                                    .pt_2()
                                    .pb_0p5()
                                    .child(Icon::new(IconName::File).xsmall().text_color(palette.secondary))
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(name_of(&path).to_string()))
                                    .child(div().flex_1().min_w_0().truncate().text_xs().text_color(palette.tertiary).child(path.clone()))
                                    .child(div().text_xs().text_color(palette.secondary).child(list.len().to_string())),
                            )
                            .children(list.into_iter().enumerate().map(|(index, diagnostic)| {
                                let (icon, color) = match diagnostic.severity {
                                    1 => (IconName::CircleX, palette.red),
                                    2 => (IconName::TriangleAlert, palette.orange),
                                    _ => (IconName::Info, palette.accent),
                                };
                                let open_path = path.clone();
                                let (line, column) = (diagnostic.line, diagnostic.column);
                                h_flex()
                                    .id(SharedString::from(format!("problem-{path}-{index}")))
                                    .items_start()
                                    .gap_2()
                                    .pl_6()
                                    .pr_3()
                                    .py_0p5()
                                    .cursor_pointer()
                                    .hover(move |style| style.bg(palette.hover))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let path = open_path.clone();
                                        this.ide.update(cx, |ide, cx| ide.open_file_at(path, Some((line, column)), window, cx))
                                    }))
                                    .child(Icon::new(icon).xsmall().mt(px(2.)).text_color(color))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .child(match &diagnostic.source {
                                                Some(source) => format!("{} ({source})", diagnostic.message),
                                                None => diagnostic.message.clone(),
                                            }),
                                    )
                                    .child(div().text_xs().text_color(palette.tertiary).child(format!("{line}:{column}")))
                            }))
                    })),
            )
    }
}
