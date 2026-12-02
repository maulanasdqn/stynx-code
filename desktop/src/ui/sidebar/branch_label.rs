use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::{IntoElement, ParentElement as _, Styled as _, div, px};

use crate::ui::theme::Palette;

const BRANCH_WIDTH: f32 = 110.;

pub(super) fn render_branch(branch: &str, palette: Palette) -> impl IntoElement {
    h_flex()
        .flex_shrink_0()
        .max_w(px(BRANCH_WIDTH))
        .gap_1()
        .text_xs()
        .text_color(palette.tertiary)
        .child(Icon::new(IconName::GitBranch).xsmall().text_color(palette.tertiary))
        .child(div().truncate().child(branch.to_string()))
}
