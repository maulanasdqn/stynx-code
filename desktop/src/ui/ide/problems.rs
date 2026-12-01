use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::state::ide::{Diagnostic, IdeState, extract_name};
use crate::ui::theme::{self, Palette};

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

struct ProblemRow {
    path: String,
    index: usize,
    diagnostic: Diagnostic,
}

impl Render for ProblemsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let files = list_problems(self.ide.read(cx));
        let empty = files.is_empty();

        v_flex()
            .size_full()
            .child(render_header(palette))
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
                    .children(files.into_iter().map(|file| Self::render_file(file, palette, cx))),
            )
    }
}

impl ProblemsPanel {
    fn render_file((path, list): (String, Vec<Diagnostic>), palette: Palette, cx: &Context<Self>) -> impl IntoElement {
        v_flex()
            .child(render_file_header(&path, list.len(), palette))
            .children(list.into_iter().enumerate().map(|(index, diagnostic)| {
                Self::render_problem(ProblemRow { path: path.clone(), index, diagnostic }, palette, cx)
            }))
    }

    fn render_problem(row: ProblemRow, palette: Palette, cx: &Context<Self>) -> impl IntoElement {
        let ProblemRow { path, index, diagnostic } = row;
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
            .child(div().flex_1().min_w_0().text_xs().child(format_message(&diagnostic)))
            .child(div().text_xs().text_color(palette.tertiary).child(format!("{line}:{column}")))
    }
}

fn list_problems(ide: &IdeState) -> Vec<(String, Vec<Diagnostic>)> {
    ide.diagnostics()
        .iter()
        .map(|(path, list)| {
            let mut list = list.clone();
            list.sort_by_key(|diagnostic| (diagnostic.severity, diagnostic.line, diagnostic.column));
            (path.clone(), list)
        })
        .collect()
}

fn render_header(palette: Palette) -> impl IntoElement {
    h_flex()
        .px_3()
        .h(px(36.))
        .border_b_1()
        .border_color(palette.separator)
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Problems"))
}

fn render_file_header(path: &str, count: usize, palette: Palette) -> impl IntoElement {
    h_flex()
        .gap_1p5()
        .px_3()
        .pt_2()
        .pb_0p5()
        .child(Icon::new(IconName::File).xsmall().text_color(palette.secondary))
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(extract_name(path).to_string()))
        .child(div().flex_1().min_w_0().truncate().text_xs().text_color(palette.tertiary).child(path.to_string()))
        .child(div().text_xs().text_color(palette.secondary).child(count.to_string()))
}

fn format_message(diagnostic: &Diagnostic) -> String {
    match &diagnostic.source {
        Some(source) => format!("{} ({source})", diagnostic.message),
        None => diagnostic.message.clone(),
    }
}
