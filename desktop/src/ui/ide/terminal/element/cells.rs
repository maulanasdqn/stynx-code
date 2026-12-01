use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Term, point_to_viewport};
use gpui_kit::Hsla;

use super::super::colors::TerminalColors;
use super::text::{TextBatches, build_text_style};

#[derive(Default)]
pub(super) struct Cells {
    pub(super) backgrounds: Spans,
    pub(super) selection: Spans,
    pub(super) text: TextBatches,
}

impl Cells {
    pub(super) fn from_term<T: EventListener>(term: &Term<T>, colors: &TerminalColors) -> Self {
        let content = term.renderable_content();
        let (overrides, cursor, selection) = (content.colors, content.cursor, content.selection);
        let selection_color = colors.selection();
        let mut cells = Self::default();
        for indexed in content.display_iter {
            let cell = indexed.cell;
            let Some(viewport) = point_to_viewport(content.display_offset, indexed.point) else { continue };
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            let (line, column) = (viewport.line, viewport.column.0);
            let columns = if cell.flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 };
            let cell_colors = colors.resolve_cell(cell, overrides);
            if let Some(background) = cell_colors.background {
                cells.backgrounds.push(line, column, columns, background);
            }
            if selection.is_some_and(|range| range.contains_cell(&indexed, cursor.point, cursor.shape)) {
                cells.selection.push(line, column, columns, selection_color);
            }
            if !cell.flags.contains(Flags::HIDDEN) {
                cells.text.push(line, column, cell, build_text_style(cell, cell_colors.foreground, colors, overrides));
            }
        }
        cells
    }
}

pub(super) struct Span {
    pub(super) line: usize,
    pub(super) column: usize,
    pub(super) columns: usize,
    pub(super) color: Hsla,
}

#[derive(Default)]
pub(super) struct Spans(pub(super) Vec<Span>);

impl Spans {
    fn push(&mut self, line: usize, column: usize, columns: usize, color: Hsla) {
        if let Some(last) = self.0.last_mut()
            && last.line == line
            && last.column + last.columns == column
            && last.color == color
        {
            last.columns += columns;
        } else {
            self.0.push(Span { line, column, columns, color });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spans_merge_adjacent_cells_of_one_color() {
        let red: Hsla = gpui_kit::rgb(0xff0000).into();
        let blue: Hsla = gpui_kit::rgb(0x0000ff).into();
        let mut spans = Spans::default();
        spans.push(0, 0, 1, red);
        spans.push(0, 1, 2, red);
        spans.push(0, 3, 1, blue);
        spans.push(1, 4, 1, blue);
        let merged: Vec<_> = spans.0.iter().map(|span| (span.line, span.column, span.columns)).collect();
        assert_eq!(merged, [(0, 0, 3), (0, 3, 1), (1, 4, 1)]);
    }
}
