use std::sync::RwLock;
use std::sync::LazyLock;

use ratatui::style::Color;

mod palettes;

pub use palettes::{catppuccin_mocha, gruvbox_dark, rose_pine, stynx, tokyo_night};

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
    stynx(),
    rose_pine(),
    catppuccin_mocha(),
    tokyo_night(),
    gruvbox_dark(),
];

static CURRENT: LazyLock<RwLock<Theme>> = LazyLock::new(|| RwLock::new(stynx()));

pub fn current() -> Theme { *CURRENT.read().unwrap() }

pub fn set_theme(id: &str) -> bool {
    for t in THEMES {
        if t.id == id {
            *CURRENT.write().unwrap() = *t;
            return true;
        }
    }
    false
}

#[allow(non_snake_case)] pub fn BASE()    -> Color { current().base }
#[allow(non_snake_case)] pub fn SURFACE() -> Color { current().surface }
#[allow(non_snake_case)] pub fn OVERLAY() -> Color { current().overlay }
#[allow(non_snake_case)] pub fn MUTED()   -> Color { current().muted }
#[allow(non_snake_case)] pub fn SUBTLE()  -> Color { current().subtle }
#[allow(non_snake_case)] pub fn TEXT()    -> Color { current().text }
#[allow(non_snake_case)] pub fn LOVE()    -> Color { current().love }
#[allow(non_snake_case)] pub fn GOLD()    -> Color { current().gold }
#[allow(non_snake_case)] pub fn ROSE()    -> Color { current().rose }
#[allow(non_snake_case)] pub fn PINE()    -> Color { current().pine }
#[allow(non_snake_case)] pub fn FOAM()    -> Color { current().foam }
#[allow(non_snake_case)] pub fn IRIS()    -> Color { current().iris }
#[allow(non_snake_case)] pub fn HL_MED()  -> Color { current().hl_med }
#[allow(non_snake_case)] pub fn HL_HIGH() -> Color { current().hl_high }

#[allow(non_snake_case)] pub fn BACKGROUND()         -> Color { current().background }
#[allow(non_snake_case)] pub fn BACKGROUND_PANEL()   -> Color { current().background_panel }
#[allow(non_snake_case)] pub fn BACKGROUND_ELEMENT() -> Color { current().background_element }
#[allow(non_snake_case)] pub fn BACKGROUND_MENU()    -> Color { current().background_menu }
#[allow(non_snake_case)] pub fn TEXT_MUTED()         -> Color { current().text_muted }
#[allow(non_snake_case)] pub fn BORDER()             -> Color { current().border }
#[allow(non_snake_case)] pub fn BORDER_ACTIVE()      -> Color { current().border_active }
#[allow(non_snake_case)] pub fn PRIMARY()            -> Color { current().primary }
#[allow(non_snake_case)] pub fn ACCENT()             -> Color { current().accent }
#[allow(non_snake_case)] pub fn SUCCESS()            -> Color { current().success }
#[allow(non_snake_case)] pub fn WARNING()            -> Color { current().warning }
#[allow(non_snake_case)] pub fn ERROR()              -> Color { current().error }

pub fn blend(fg: Color, bg: Color, amount: f32) -> Color {
    match (fg, bg) {
        (Color::Rgb(fr, fg_, fb), Color::Rgb(br, bg_, bb)) => {
            let mix = |f: u8, b: u8| (b as f32 + (f as f32 - b as f32) * amount).round() as u8;
            Color::Rgb(mix(fr, br), mix(fg_, bg_), mix(fb, bb))
        }
        _ => bg,
    }
}
