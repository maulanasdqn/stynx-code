use alacritty_terminal::index::{Column, Point as GridPoint, Side};
use alacritty_terminal::term::viewport_to_point;
use gpui_kit::{Bounds, Pixels, Point, Size, point, px, size};

use super::super::view::GridSize;

const PADDING: Point<Pixels> = point(px(10.), px(4.));

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridGeometry {
    pub(super) origin: Point<Pixels>,
    pub(super) cell: Size<Pixels>,
    pub(super) size: GridSize,
}

impl GridGeometry {
    pub(super) fn from_bounds(bounds: Bounds<Pixels>, cell: Size<Pixels>) -> Self {
        let size = GridSize {
            columns: (((bounds.size.width - PADDING.x) / cell.width).floor() as usize).max(2),
            lines: (((bounds.size.height - PADDING.y) / cell.height).floor() as usize).max(1),
        };
        Self { origin: bounds.origin + PADDING, cell, size }
    }

    pub fn line_height(&self) -> Pixels {
        self.cell.height
    }

    pub fn compute_cell(&self, position: Point<Pixels>) -> GridPoint<usize> {
        let local = position - self.origin;
        let column = ((local.x / self.cell.width).max(0.) as usize).min(self.size.columns - 1);
        let line = ((local.y / self.cell.height).max(0.) as usize).min(self.size.lines - 1);
        GridPoint::new(line, Column(column))
    }

    pub fn compute_point(&self, position: Point<Pixels>, display_offset: usize) -> (GridPoint, Side) {
        let local = position - self.origin;
        let x = local.x / self.cell.width;
        let y = local.y / self.cell.height;
        let last_column = self.size.columns - 1;
        let (line, column, side) = if y < 0. {
            (0, 0, Side::Left)
        } else if y >= self.size.lines as f32 {
            (self.size.lines - 1, last_column, Side::Right)
        } else if x < 0. {
            (y as usize, 0, Side::Left)
        } else if x >= self.size.columns as f32 {
            (y as usize, last_column, Side::Right)
        } else {
            (y as usize, x as usize, if x.fract() < 0.5 { Side::Left } else { Side::Right })
        };
        (viewport_to_point(display_offset, GridPoint::new(line, Column(column))), side)
    }

    pub(super) fn compute_cell_bounds(&self, line: usize, column: usize, columns: usize) -> Bounds<Pixels> {
        Bounds::new(
            point(self.origin.x + self.cell.width * column as f32, self.origin.y + self.cell.height * line as f32),
            size(self.cell.width * columns as f32, self.cell.height),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::index::Line;

    fn build_geometry() -> GridGeometry {
        GridGeometry {
            origin: point(px(10.), px(20.)),
            cell: size(px(8.), px(16.)),
            size: GridSize { columns: 10, lines: 5 },
        }
    }

    #[test]
    fn test_maps_positions_to_cells() {
        let grid = build_geometry();
        assert_eq!(grid.compute_cell(point(px(10.), px(20.))), GridPoint::new(0, Column(0)));
        assert_eq!(grid.compute_cell(point(px(35.), px(53.))), GridPoint::new(2, Column(3)));
        assert_eq!(grid.compute_cell(point(px(0.), px(0.))), GridPoint::new(0, Column(0)));
        assert_eq!(grid.compute_cell(point(px(500.), px(500.))), GridPoint::new(4, Column(9)));
    }

    #[test]
    fn test_selection_points_track_cell_halves_and_scrollback() {
        let grid = build_geometry();
        assert_eq!(grid.compute_point(point(px(19.), px(21.)), 0), (GridPoint::new(Line(0), Column(1)), Side::Left));
        assert_eq!(grid.compute_point(point(px(23.), px(21.)), 0), (GridPoint::new(Line(0), Column(1)), Side::Right));
        assert_eq!(grid.compute_point(point(px(23.), px(37.)), 3), (GridPoint::new(Line(-2), Column(1)), Side::Right));
        assert_eq!(grid.compute_point(point(px(500.), px(30.)), 0), (GridPoint::new(Line(0), Column(9)), Side::Right));
        assert_eq!(grid.compute_point(point(px(0.), px(30.)), 0), (GridPoint::new(Line(0), Column(0)), Side::Left));
        assert_eq!(grid.compute_point(point(px(50.), px(0.)), 0), (GridPoint::new(Line(0), Column(0)), Side::Left));
        assert_eq!(grid.compute_point(point(px(50.), px(500.)), 0), (GridPoint::new(Line(4), Column(9)), Side::Right));
    }
}
