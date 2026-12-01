use std::sync::RwLock;
use std::sync::LazyLock;

use ratatui::style::Color;

mod palettes;

pub use palettes::{build_catppuccin_mocha, build_gruvbox_dark, build_rose_pine, build_stynx, build_tokyo_night};

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub base: Color,
    pub surface: Color,
    pub overlay: Color,
    pub muted: Color,
    pub subtle: Color,
    pub text: Color,
    pub love: Color,
    pub gold: Color,
    pub rose: Color,
    pub pine: Color,
    pub foam: Color,
    pub iris: Color,
    pub hl_med: Color,
    pub hl_high: Color,

    pub background: Color,
    pub background_panel: Color,
    pub background_element: Color,
    pub background_menu: Color,
    pub text_muted: Color,
    pub border: Color,
    pub border_active: Color,
    pub primary: Color,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
}

pub const THEMES: &[Theme] = &[
    build_stynx(),
    build_rose_pine(),
    build_catppuccin_mocha(),
    build_tokyo_night(),
    build_gruvbox_dark(),
];

static CURRENT: LazyLock<RwLock<Theme>> = LazyLock::new(|| RwLock::new(build_stynx()));

pub fn get_current() -> Theme { *CURRENT.read().unwrap() }

pub fn set_theme(id: &str) -> bool {
    for t in THEMES {
        if t.id == id {
            *CURRENT.write().unwrap() = *t;
            return true;
        }
    }
    false
}

#[allow(non_snake_case)] pub fn get_base()    -> Color { get_current().base }
#[allow(non_snake_case)] pub fn get_surface() -> Color { get_current().surface }
#[allow(non_snake_case)] pub fn get_overlay() -> Color { get_current().overlay }
#[allow(non_snake_case)] pub fn get_muted()   -> Color { get_current().muted }
#[allow(non_snake_case)] pub fn get_subtle()  -> Color { get_current().subtle }
#[allow(non_snake_case)] pub fn get_text()    -> Color { get_current().text }
#[allow(non_snake_case)] pub fn get_love()    -> Color { get_current().love }
#[allow(non_snake_case)] pub fn get_gold()    -> Color { get_current().gold }
#[allow(non_snake_case)] pub fn get_rose()    -> Color { get_current().rose }
#[allow(non_snake_case)] pub fn get_pine()    -> Color { get_current().pine }
#[allow(non_snake_case)] pub fn get_foam()    -> Color { get_current().foam }
#[allow(non_snake_case)] pub fn get_iris()    -> Color { get_current().iris }
#[allow(non_snake_case)] pub fn get_highlight_medium()  -> Color { get_current().hl_med }
#[allow(non_snake_case)] pub fn get_highlight_high() -> Color { get_current().hl_high }

#[allow(non_snake_case)] pub fn get_background()         -> Color { get_current().background }
#[allow(non_snake_case)] pub fn get_background_panel()   -> Color { get_current().background_panel }
#[allow(non_snake_case)] pub fn get_background_element() -> Color { get_current().background_element }
#[allow(non_snake_case)] pub fn get_background_menu()    -> Color { get_current().background_menu }
#[allow(non_snake_case)] pub fn get_text_muted()         -> Color { get_current().text_muted }
#[allow(non_snake_case)] pub fn get_border()             -> Color { get_current().border }
#[allow(non_snake_case)] pub fn get_border_active()      -> Color { get_current().border_active }
#[allow(non_snake_case)] pub fn get_primary()            -> Color { get_current().primary }
#[allow(non_snake_case)] pub fn get_accent()             -> Color { get_current().accent }
#[allow(non_snake_case)] pub fn get_success()            -> Color { get_current().success }
#[allow(non_snake_case)] pub fn get_warning()            -> Color { get_current().warning }
#[allow(non_snake_case)] pub fn get_error()              -> Color { get_current().error }

pub fn blend(fg: Color, bg: Color, amount: f32) -> Color {
    match (fg, bg) {
        (Color::Rgb(fr, fg_, fb), Color::Rgb(br, bg_, bb)) => {
            let mix = |f: u8, b: u8| (b as f32 + (f as f32 - b as f32) * amount).round() as u8;
            Color::Rgb(mix(fr, br), mix(fg_, bg_), mix(fb, bb))
        }
        _ => bg,
    }
}
