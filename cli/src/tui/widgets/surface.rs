use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};

use crate::tui::theme;

pub const SURFACE_PADDING_X: u16 = 2;
pub const SURFACE_EDGE_ROWS: u16 = 2;

fn compute_edge_glyphs(x: u16, area: Rect) -> (&'static str, &'static str) {
    let right = area.x + area.width - 1;
    if x == area.x {
        ("▗", "▝")
    } else if x == right {
        ("▖", "▘")
    } else {
        ("▄", "▀")
    }
}

pub fn paint_soft_surface(area: Rect, buf: &mut Buffer, fill: Color) -> Rect {
    if area.height < SURFACE_EDGE_ROWS + 1 || area.width < SURFACE_PADDING_X * 2 + 1 {
        buf.set_style(area, Style::default().bg(fill));
        return area;
    }
    let edge = Style::default().fg(fill).bg(theme::get_background());
    let bottom = area.y + area.height - 1;
    for x in area.x..area.x + area.width {
        let (top_glyph, bottom_glyph) = compute_edge_glyphs(x, area);
        buf[(x, area.y)].set_symbol(top_glyph).set_style(edge);
        buf[(x, bottom)].set_symbol(bottom_glyph).set_style(edge);
    }
    let body = Rect { y: area.y + 1, height: area.height - SURFACE_EDGE_ROWS, ..area };
    for y in body.y..body.y + body.height {
        for x in body.x..body.x + body.width {
            buf[(x, y)].set_symbol(" ").set_style(Style::default().bg(fill));
        }
    }
    Rect {
        x: body.x + SURFACE_PADDING_X,
        width: body.width - SURFACE_PADDING_X * 2,
        ..body
    }
}
