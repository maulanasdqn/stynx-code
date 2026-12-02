use gpui_kit::{FontWeight, IntoElement, ParentElement as _, Styled as _, div, px, rgb};

const DEFAULT_TILE: u32 = 0x6e6e73;
const LIGHT_TEXT: u32 = 0xffffff;
const DARK_TEXT: u32 = 0x1d1d1f;
const ONE_LETTER_SCALE: f32 = 0.48;
const TWO_LETTER_SCALE: f32 = 0.38;
const CORNER_SCALE: f32 = 0.28;

struct TileStyle {
    letters: &'static str,
    fill: u32,
    is_dark_text: bool,
}

const fn build_tile(letters: &'static str, fill: u32) -> TileStyle {
    TileStyle { letters, fill, is_dark_text: false }
}

fn find_tile(id: &str) -> TileStyle {
    match id {
        "claude" => build_tile("A", 0xd97757),
        "openai" => build_tile("O", 0x10a37f),
        "gemini" => build_tile("G", 0x4285f4),
        "xai" => build_tile("x", 0x1d1d1f),
        "mistral" => build_tile("M", 0xfa520f),
        "deepseek" => build_tile("D", 0x4d6bfe),
        "qwen" => build_tile("Q", 0x615ced),
        "moonshot" => build_tile("K", 0x2a2f3a),
        "zai" => build_tile("Z", 0x2d5bff),
        "minimax" => build_tile("MM", 0xe2167e),
        "mimo" => build_tile("Mi", 0xff6900),
        "openrouter" => build_tile("OR", 0x6467f2),
        "vercel" => build_tile("V", 0x1d1d1f),
        "groq" => build_tile("Gq", 0xf55036),
        "cerebras" => build_tile("C", 0xf15a29),
        "together" => build_tile("T", 0x0f6fff),
        "fireworks" => build_tile("F", 0x6720ff),
        "deepinfra" => build_tile("DI", 0x2563eb),
        "huggingface" => TileStyle { letters: "HF", fill: 0xffd21e, is_dark_text: true },
        "nvidia" => build_tile("N", 0x76b900),
        "azure" => build_tile("Az", 0x0078d4),
        "ollama" => build_tile("Ol", 0x3a3a3c),
        "lmstudio" => build_tile("LM", 0x4f46e5),
        _ => build_tile("+", DEFAULT_TILE),
    }
}

pub fn render_monogram(id: &str, size: f32) -> impl IntoElement {
    let style = find_tile(id);
    let text = if style.is_dark_text { DARK_TEXT } else { LIGHT_TEXT };
    let scale = if style.letters.len() > 1 { TWO_LETTER_SCALE } else { ONE_LETTER_SCALE };
    div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * CORNER_SCALE))
        .bg(rgb(style.fill))
        .text_color(rgb(text))
        .text_size(px(size * scale))
        .font_weight(FontWeight::BOLD)
        .child(style.letters)
}
