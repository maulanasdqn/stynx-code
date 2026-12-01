use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use gpui_kit::{Hsla, Rgba};

const SELECTION_ALPHA: f32 = 0x55 as f32 / 255.;
const DIM_ALPHA: f32 = 0.5;

const FOREGROUND: usize = NamedColor::Foreground as usize;
const BACKGROUND: usize = NamedColor::Background as usize;
const CURSOR: usize = NamedColor::Cursor as usize;
const DIM_BLACK: usize = NamedColor::DimBlack as usize;
const DIM_WHITE: usize = NamedColor::DimWhite as usize;
const BRIGHT_FOREGROUND: usize = NamedColor::BrightForeground as usize;

pub struct TerminalColors {
    ansi: [Rgb; 16],
    foreground: Rgb,
    background: Rgb,
    cursor: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellColors {
    pub foreground: Hsla,
    pub background: Option<Hsla>,
}

const fn to_rgb(value: u32) -> Rgb {
    Rgb { r: (value >> 16) as u8, g: (value >> 8) as u8, b: value as u8 }
}

static DARK: TerminalColors = TerminalColors {
    ansi: [
        to_rgb(0x1e1e1e),
        to_rgb(0xff453a),
        to_rgb(0x32d74b),
        to_rgb(0xffd60a),
        to_rgb(0x0a84ff),
        to_rgb(0xff9f0a),
        to_rgb(0x64d2ff),
        to_rgb(0xd1d1d6),
        to_rgb(0x636366),
        to_rgb(0xff453a),
        to_rgb(0x32d74b),
        to_rgb(0xffd60a),
        to_rgb(0x0a84ff),
        to_rgb(0xff9f0a),
        to_rgb(0x64d2ff),
        to_rgb(0xffffff),
    ],
    foreground: to_rgb(0xdddddd),
    background: to_rgb(0x1e1e1e),
    cursor: to_rgb(0x0a84ff),
};

static LIGHT: TerminalColors = TerminalColors {
    ansi: [
        to_rgb(0x1d1d1f),
        to_rgb(0xff3b30),
        to_rgb(0x28cd41),
        to_rgb(0xa05a00),
        to_rgb(0x007aff),
        to_rgb(0xff9500),
        to_rgb(0x0071a4),
        to_rgb(0x8e8e93),
        to_rgb(0x636366),
        to_rgb(0xff3b30),
        to_rgb(0x28cd41),
        to_rgb(0xa05a00),
        to_rgb(0x007aff),
        to_rgb(0xff9500),
        to_rgb(0x0071a4),
        to_rgb(0x1d1d1f),
    ],
    foreground: to_rgb(0x262626),
    background: to_rgb(0xffffff),
    cursor: to_rgb(0x007aff),
};

impl TerminalColors {
    pub fn from_appearance(dark: bool) -> &'static Self {
        if dark { &DARK } else { &LIGHT }
    }

    pub fn selection(&self) -> Hsla {
        to_hsla(self.cursor).opacity(SELECTION_ALPHA)
    }

    pub fn resolve_indexed(&self, index: usize, overrides: &Colors) -> Rgb {
        overrides[index].unwrap_or_else(|| self.get_default_color(index))
    }

    pub fn resolve(&self, color: Color, overrides: &Colors) -> Rgb {
        match color {
            Color::Spec(rgb) => rgb,
            Color::Named(name) => self.resolve_indexed(name as usize, overrides),
            Color::Indexed(index) => self.resolve_indexed(index as usize, overrides),
        }
    }

    pub fn resolve_cell(&self, cell: &Cell, overrides: &Colors) -> CellColors {
        let foreground = self.resolve(apply_bold(cell.fg, cell.flags), overrides);
        let background = self.resolve(cell.bg, overrides);
        let default_background = cell.bg == Color::Named(NamedColor::Background);
        let (foreground, background) = if cell.flags.contains(Flags::INVERSE) {
            (background, Some(foreground))
        } else {
            (foreground, (!default_background).then_some(background))
        };
        let mut foreground = to_hsla(foreground);
        if cell.flags.contains(Flags::DIM) {
            foreground = foreground.opacity(DIM_ALPHA);
        }
        CellColors { foreground, background: background.map(to_hsla) }
    }

    fn get_default_color(&self, index: usize) -> Rgb {
        match index {
            0..16 => self.ansi[index],
            16..232 => compute_cube_color(index - 16),
            232..256 => compute_gray_color(index - 232),
            FOREGROUND | BRIGHT_FOREGROUND => self.foreground,
            BACKGROUND => self.background,
            CURSOR => self.cursor,
            DIM_BLACK..=DIM_WHITE => blend_colors(self.ansi[index - DIM_BLACK], self.background),
            _ => blend_colors(self.foreground, self.background),
        }
    }
}

pub fn to_hsla(rgb: Rgb) -> Hsla {
    Rgba { r: rgb.r as f32 / 255., g: rgb.g as f32 / 255., b: rgb.b as f32 / 255., a: 1. }.into()
}

fn apply_bold(color: Color, flags: Flags) -> Color {
    if !flags.contains(Flags::BOLD) {
        return color;
    }
    match color {
        Color::Named(name) if (name as usize) < 8 => Color::Named(name.to_bright()),
        Color::Indexed(index) if index < 8 => Color::Indexed(index + 8),
        other => other,
    }
}

fn compute_cube_color(index: usize) -> Rgb {
    let level = |step: usize| if step == 0 { 0 } else { (55 + step * 40) as u8 };
    Rgb { r: level(index / 36), g: level(index / 6 % 6), b: level(index % 6) }
}

fn compute_gray_color(index: usize) -> Rgb {
    let value = (8 + index * 10) as u8;
    Rgb { r: value, g: value, b: value }
}

fn blend_colors(color: Rgb, background: Rgb) -> Rgb {
    let blend = |a: u8, b: u8| ((a as u16 + b as u16) / 2) as u8;
    Rgb { r: blend(color.r, background.r), g: blend(color.g, background.g), b: blend(color.b, background.b) }
}

#[cfg(test)]
mod tests;
