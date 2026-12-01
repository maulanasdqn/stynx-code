use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Term, point_to_viewport};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};
use gpui_kit::{App, BorderStyle, Bounds, Hsla, Pixels, ShapedLine, TextAlign, Window, fill, outline, point, px, size};

use super::super::colors::{TerminalColors, to_hsla};
use super::coordinates::GridGeometry;
use super::text::{Typeface, build_text_style};

const BEAM_WIDTH: Pixels = px(2.);

pub(super) struct CursorLayout {
    bounds: Bounds<Pixels>,
    shape: CursorShape,
    color: Hsla,
    text: Option<ShapedLine>,
}

impl CursorLayout {
    pub(super) fn new<T: EventListener>(
        term: &Term<T>,
        colors: &TerminalColors,
        grid: &GridGeometry,
        focused: bool,
        typeface: &Typeface,
        window: &Window,
    ) -> Option<Self> {
        let cursor = term.renderable_content().cursor;
        let viewport = point_to_viewport(term.grid().display_offset(), cursor.point)
            .filter(|viewport| cursor.shape != CursorShape::Hidden && viewport.line < grid.size.lines)?;
        let overrides = term.colors();
        let cell = &term.grid()[cursor.point];
        let columns = if cell.flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 };
        let shape = if focused { cursor.shape } else { CursorShape::HollowBlock };
        let text = (shape == CursorShape::Block && !matches!(cell.c, ' ' | '\t')).then(|| {
            let background = to_hsla(colors.resolve(Color::Named(NamedColor::Background), overrides));
            let mut text = cell.c.to_string();
            text.extend(cell.zerowidth().into_iter().flatten());
            typeface.shape(text, &build_text_style(cell, background, colors, overrides), window)
        });
        Some(Self {
            bounds: grid.compute_cell_bounds(viewport.line, viewport.column.0, columns),
            shape,
            color: to_hsla(colors.resolve(Color::Named(NamedColor::Cursor), overrides)),
            text,
        })
    }

    pub(super) fn paint(&self, line_height: Pixels, window: &mut Window, cx: &mut App) {
        let bounds = self.bounds;
        match self.shape {
            CursorShape::Block => {
                window.paint_quad(fill(bounds, self.color));
                if let Some(text) = &self.text {
                    text.paint(bounds.origin, line_height, TextAlign::Left, None, window, cx).ok();
                }
            }
            CursorShape::Beam => {
                window.paint_quad(fill(Bounds::new(bounds.origin, size(BEAM_WIDTH, bounds.size.height)), self.color))
            }
            CursorShape::Underline => window.paint_quad(fill(
                Bounds::new(point(bounds.origin.x, bounds.bottom() - BEAM_WIDTH), size(bounds.size.width, BEAM_WIDTH)),
                self.color,
            )),
            CursorShape::HollowBlock => window.paint_quad(outline(bounds, self.color, BorderStyle::Solid)),
            CursorShape::Hidden => {}
        }
    }
}
