use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};

use super::SearchPanel;
use crate::application::workspace::search::{SearchFile, SearchMatch};
use crate::state::ide::extract_name;
use crate::ui::theme::Palette;

struct ResultStyle {
    palette: Palette,
    mono: SharedString,
}

struct MatchRow {
    path: String,
    found: SearchMatch,
}

impl SearchPanel {
    pub(super) fn render_results(files: Vec<SearchFile>, palette: Palette, cx: &Context<Self>) -> Div {
        let result_style = ResultStyle { palette, mono: cx.theme().mono_font_family.clone() };
        v_flex().children(files.into_iter().map(|file| Self::render_file(file, &result_style, cx)))
    }

    fn render_file(file: SearchFile, result_style: &ResultStyle, cx: &Context<Self>) -> impl IntoElement {
        let path = file.path.clone();
        v_flex()
            .pb_1()
            .child(render_file_header(&path, file.matches.len(), result_style.palette))
            .children(file.matches.into_iter().map(|found| {
                Self::render_match(MatchRow { path: path.clone(), found }, result_style, cx)
            }))
    }

    fn render_match(row: MatchRow, result_style: &ResultStyle, cx: &Context<Self>) -> impl IntoElement {
        let MatchRow { path, found } = row;
        let palette = result_style.palette;
        let open_path = path.clone();
        let (line, column) = (found.line as u32, found.column as u32);
        h_flex()
            .id(SharedString::from(format!("match-{path}-{}-{}", found.line, found.column)))
            .gap_2()
            .pl_7()
            .pr_3()
            .py_0p5()
            .cursor_pointer()
            .hover(move |style| style.bg(palette.hover))
            .on_click(cx.listener(move |this, _, window, cx| {
                let path = open_path.clone();
                this.ide.update(cx, |ide, cx| ide.open_file_at(path, Some((line, column)), window, cx))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .font_family(result_style.mono.clone())
                    .child(found.preview.trim().to_string()),
            )
            .child(div().text_xs().text_color(palette.tertiary).child(format!("{}", found.line)))
    }
}

fn render_file_header(path: &str, count: usize, palette: Palette) -> impl IntoElement {
    h_flex()
        .gap_1p5()
        .px_3()
        .py_1()
        .child(Icon::new(IconName::File).xsmall().text_color(palette.secondary))
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(extract_name(path).to_string()))
        .child(div().flex_1().min_w_0().truncate().text_xs().text_color(palette.tertiary).child(path.to_string()))
        .child(div().text_xs().text_color(palette.secondary).child(count.to_string()))
}
