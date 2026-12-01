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

const fn hex(value: u32) -> Rgb {
    Rgb { r: (value >> 16) as u8, g: (value >> 8) as u8, b: value as u8 }
}

static DARK: TerminalColors = TerminalColors {
    ansi: [
        hex(0x1e1e1e),
        hex(0xff453a),
        hex(0x32d74b),
        hex(0xffd60a),
        hex(0x0a84ff),
        hex(0xff9f0a),
        hex(0x64d2ff),
        hex(0xd1d1d6),
        hex(0x636366),
        hex(0xff453a),
        hex(0x32d74b),
        hex(0xffd60a),
        hex(0x0a84ff),
        hex(0xff9f0a),
        hex(0x64d2ff),
        hex(0xffffff),
    ],
    foreground: hex(0xdddddd),
    background: hex(0x1e1e1e),
    cursor: hex(0x0a84ff),
};

static LIGHT: TerminalColors = TerminalColors {
    ansi: [
        hex(0x1d1d1f),
        hex(0xff3b30),
        hex(0x28cd41),
        hex(0xa05a00),
        hex(0x007aff),
        hex(0xff9500),
        hex(0x0071a4),
        hex(0x8e8e93),
        hex(0x636366),
        hex(0xff3b30),
        hex(0x28cd41),
        hex(0xa05a00),
        hex(0x007aff),
        hex(0xff9500),
        hex(0x0071a4),
        hex(0x1d1d1f),
    ],
    foreground: hex(0x262626),
    background: hex(0xffffff),
    cursor: hex(0x007aff),
};

impl TerminalColors {
    pub fn for_appearance(dark: bool) -> &'static Self {
        if dark { &DARK } else { &LIGHT }
    }

    pub fn selection(&self) -> Hsla {
        to_hsla(self.cursor).opacity(SELECTION_ALPHA)
    }

    pub fn indexed(&self, index: usize, overrides: &Colors) -> Rgb {
        overrides[index].unwrap_or_else(|| self.default_indexed(index))
    }

    pub fn resolve(&self, color: Color, overrides: &Colors) -> Rgb {
        match color {
            Color::Spec(rgb) => rgb,
            Color::Named(name) => self.indexed(name as usize, overrides),
            Color::Indexed(index) => self.indexed(index as usize, overrides),
        }
    }

    pub fn cell(&self, cell: &Cell, overrides: &Colors) -> CellColors {
        let foreground = self.resolve(brighten(cell.fg, cell.flags), overrides);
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

    fn default_indexed(&self, index: usize) -> Rgb {
        match index {
            0..16 => self.ansi[index],
            16..232 => cube(index - 16),
            232..256 => gray(index - 232),
            FOREGROUND | BRIGHT_FOREGROUND => self.foreground,
            BACKGROUND => self.background,
            CURSOR => self.cursor,
            DIM_BLACK..=DIM_WHITE => mix(self.ansi[index - DIM_BLACK], self.background),
            _ => mix(self.foreground, self.background),
        }
    }
}

pub fn to_hsla(rgb: Rgb) -> Hsla {
    Rgba { r: rgb.r as f32 / 255., g: rgb.g as f32 / 255., b: rgb.b as f32 / 255., a: 1. }.into()
}

fn brighten(color: Color, flags: Flags) -> Color {
    if !flags.contains(Flags::BOLD) {
        return color;
    }
    match color {
        Color::Named(name) if (name as usize) < 8 => Color::Named(name.to_bright()),
        Color::Indexed(index) if index < 8 => Color::Indexed(index + 8),
        other => other,
    }
}

fn cube(index: usize) -> Rgb {
    let level = |step: usize| if step == 0 { 0 } else { (55 + step * 40) as u8 };
    Rgb { r: level(index / 36), g: level(index / 6 % 6), b: level(index % 6) }
}

fn gray(index: usize) -> Rgb {
    let value = (8 + index * 10) as u8;
    Rgb { r: value, g: value, b: value }
}

fn mix(color: Rgb, background: Rgb) -> Rgb {
    let blend = |a: u8, b: u8| ((a as u16 + b as u16) / 2) as u8;
    Rgb { r: blend(color.r, background.r), g: blend(color.g, background.g), b: blend(color.b, background.b) }
}

#[cfg(test)]
mod tests;
