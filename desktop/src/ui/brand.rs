use std::sync::{Arc, OnceLock};

use gpui_kit::{Image, ImageFormat, IntoElement, Styled as _, img, px};

const MARK_SVG: &[u8] = include_bytes!("../../assets/brand/mark.svg");

fn get_mark_image() -> Arc<Image> {
    static MARK: OnceLock<Arc<Image>> = OnceLock::new();
    MARK.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Svg, MARK_SVG.to_vec()))).clone()
}

pub fn render_mark(size: f32) -> impl IntoElement {
    img(get_mark_image()).size(px(size)).flex_shrink_0()
}
