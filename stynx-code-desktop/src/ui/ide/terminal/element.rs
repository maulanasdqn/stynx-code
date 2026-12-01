//! Paints a terminal grid: measures the monospace cell, keeps the emulator
//! and the PTY sized to the element, and draws backgrounds, selection, text
//! and the cursor. Mouse input is routed back to the [`TerminalView`].

use alacritty_terminal::event::EventListener;
use alacritty_terminal::index::{Column, Point as GridPoint, Side};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{Term, TermMode, point_to_viewport, viewport_to_point};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, BorderStyle, Bounds, ContentMask, CursorStyle, DispatchPhase, Element, ElementId, Entity, FocusHandle, Font,
    FontFeatures, GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent, ShapedLine, Size, StrikethroughStyle, Style, TextAlign,
    TextRun, UnderlineStyle, Window, fill, font, outline, point, px, relative, size,
};

use super::colors::{TerminalColors, to_hsla};
use super::view::{GridSize, TerminalView};
use crate::ui::theme;

const LINE_HEIGHT: f32 = 1.35;
const PADDING: Point<Pixels> = point(px(10.), px(4.));
const BEAM_WIDTH: Pixels = px(2.);

/// Where the grid sits in the window, for mapping mouse positions to cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridGeometry {
    origin: Point<Pixels>,
    cell: Size<Pixels>,
    size: GridSize,
}

impl GridGeometry {
    /// Fits as many whole cells as the padded bounds hold.
    fn fit(bounds: Bounds<Pixels>, cell: Size<Pixels>) -> Self {
        let size = GridSize {
            columns: (((bounds.size.width - PADDING.x) / cell.width).floor() as usize).max(2),
            lines: (((bounds.size.height - PADDING.y) / cell.height).floor() as usize).max(1),
        };
        Self { origin: bounds.origin + PADDING, cell, size }
    }

    pub fn line_height(&self) -> Pixels {
        self.cell.height
    }

    /// The viewport cell under `position`, clamped to the grid.
    pub fn cell(&self, position: Point<Pixels>) -> GridPoint<usize> {
        let local = position - self.origin;
        let column = ((local.x / self.cell.width).max(0.) as usize).min(self.size.columns - 1);
        let line = ((local.y / self.cell.height).max(0.) as usize).min(self.size.lines - 1);
        GridPoint::new(line, Column(column))
    }

    /// The buffer point and cell half under `position`. Positions above or
    /// below the grid snap to its first or last cell so drags select whole
    /// lines.
    pub fn point(&self, position: Point<Pixels>, display_offset: usize) -> (GridPoint, Side) {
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

    fn cell_bounds(&self, line: usize, column: usize, columns: usize) -> Bounds<Pixels> {
        Bounds::new(
            point(self.origin.x + self.cell.width * column as f32, self.origin.y + self.cell.height * line as f32),
            size(self.cell.width * columns as f32, self.cell.height),
        )
    }
}

pub struct TerminalElement {
    view: Entity<TerminalView>,
    focus: FocusHandle,
}

impl TerminalElement {
    pub fn new(view: Entity<TerminalView>, focus: FocusHandle) -> Self {
        Self { view, focus }
    }

    fn register_mouse_listeners(&self, layout: &LayoutState, window: &mut Window) {
        let grid = layout.grid;
        window.on_mouse_event({
            let (view, hitbox, focus) = (self.view.clone(), layout.hitbox.clone(), self.focus.clone());
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
                    focus.focus(window, cx);
                    view.update(cx, |view, cx| view.mouse_down(event, &grid, cx));
                    cx.stop_propagation();
                }
            }
        });
        window.on_mouse_event({
            let (view, hitbox) = (self.view.clone(), layout.hitbox.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    let hovered = hitbox.is_hovered(window);
                    view.update(cx, |view, cx| view.mouse_move(event, &grid, hovered, cx));
                }
            }
        });
        window.on_mouse_event({
            let (view, hitbox) = (self.view.clone(), layout.hitbox.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    let hovered = hitbox.is_hovered(window);
                    view.update(cx, |view, cx| view.mouse_up(event, &grid, hovered, cx));
                }
            }
        });
        window.on_mouse_event({
            let (view, hitbox) = (self.view.clone(), layout.hitbox.clone());
            move |event: &ScrollEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(window) {
                    view.update(cx, |view, cx| view.scroll(event, &grid, cx));
                    cx.stop_propagation();
                }
            }
        });
    }
}

pub struct LayoutState {
    hitbox: Hitbox,
    grid: GridGeometry,
    mouse_mode: bool,
    background: Option<Hsla>,
    rects: Vec<(Bounds<Pixels>, Hsla)>,
    lines: Vec<(Point<Pixels>, ShapedLine)>,
    cursor: Option<CursorLayout>,
}

/// The theme's monospace font with ligatures off, so every glyph stays on
/// its cell, and the cell it measures out.
struct Typeface {
    font: Font,
    font_size: Pixels,
    cell: Size<Pixels>,
}

impl Typeface {
    fn new(window: &Window, cx: &App) -> Self {
        let theme = cx.theme();
        let font = Font { features: FontFeatures::disable_ligatures(), ..font(theme.mono_font_family.clone()) };
        let font_size = theme.mono_font_size;
        let text_system = window.text_system();
        let width = text_system
            .advance(text_system.resolve_font(&font), font_size, 'm')
            .map_or(font_size * 0.6, |advance| advance.width);
        Self { font, font_size, cell: size(width, (font_size * LINE_HEIGHT).round()) }
    }

    fn shape(&self, text: String, style: &TextStyle, window: &Window) -> ShapedLine {
        let run = style.run(text.len(), &self.font);
        window.text_system().shape_line(text.into(), self.font_size, &[run], Some(self.cell.width))
    }
}

/// Backgrounds, selection and text of the visible cells, in viewport cells.
#[derive(Default)]
struct Cells {
    backgrounds: Spans,
    selection: Spans,
    text: TextBatches,
}

impl Cells {
    fn collect<T: EventListener>(term: &Term<T>, colors: &TerminalColors) -> Self {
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
            let cell_colors = colors.cell(cell, overrides);
            if let Some(background) = cell_colors.background {
                cells.backgrounds.push(line, column, columns, background);
            }
            if selection.is_some_and(|range| range.contains_cell(&indexed, cursor.point, cursor.shape)) {
                cells.selection.push(line, column, columns, selection_color);
            }
            if !cell.flags.contains(Flags::HIDDEN) {
                cells.text.push(line, column, cell, text_style(cell, cell_colors.foreground, colors, overrides));
            }
        }
        cells
    }
}

struct CursorLayout {
    bounds: Bounds<Pixels>,
    shape: CursorShape,
    color: Hsla,
    text: Option<ShapedLine>,
}

impl CursorLayout {
    /// A block when focused (with the character under it redrawn in the
    /// background color), an outline when not, or the shape the program set.
    fn new<T: EventListener>(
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
            typeface.shape(text, &text_style(cell, background, colors, overrides), window)
        });
        Some(Self {
            bounds: grid.cell_bounds(viewport.line, viewport.column.0, columns),
            shape,
            color: to_hsla(colors.resolve(Color::Named(NamedColor::Cursor), overrides)),
            text,
        })
    }

    fn paint(&self, line_height: Pixels, window: &mut Window, cx: &mut App) {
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

#[derive(Clone, Debug, PartialEq)]
struct TextStyle {
    color: Hsla,
    bold: bool,
    italic: bool,
    underline: Option<UnderlineStyle>,
    strikethrough: bool,
}

impl TextStyle {
    fn decorated(&self) -> bool {
        self.underline.is_some() || self.strikethrough
    }

    fn run(&self, len: usize, font: &Font) -> TextRun {
        let mut font = font.clone();
        if self.bold {
            font = font.bold();
        }
        if self.italic {
            font = font.italic();
        }
        TextRun {
            len,
            font,
            color: self.color,
            background_color: None,
            underline: self.underline,
            strikethrough: self
                .strikethrough
                .then_some(StrikethroughStyle { thickness: px(1.), color: Some(self.color) }),
        }
    }
}

/// A horizontal span of same-colored cells.
struct Span {
    line: usize,
    column: usize,
    columns: usize,
    color: Hsla,
}

#[derive(Default)]
struct Spans(Vec<Span>);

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

/// Consecutive cells on one line that shape as a single text run. Every
/// glyph is forced onto the cell grid, so a wide character ends its batch.
struct TextBatch {
    line: usize,
    column: usize,
    columns: usize,
    text: String,
    style: TextStyle,
    sealed: bool,
}

#[derive(Default)]
struct TextBatches(Vec<TextBatch>);

impl TextBatches {
    fn push(&mut self, line: usize, column: usize, cell: &Cell, style: TextStyle) {
        let wide = cell.flags.contains(Flags::WIDE_CHAR);
        let blank = matches!(cell.c, ' ' | '\t') && cell.zerowidth().is_none() && !style.decorated();
        let joins = self.0.last().is_some_and(|last| {
            !last.sealed
                && !wide
                && last.line == line
                && last.column + last.columns == column
                && (last.style == style || (blank && !last.style.decorated()))
        });
        if !joins && blank {
            return;
        }
        if !joins {
            self.0.push(TextBatch { line, column, columns: 0, text: String::new(), style, sealed: false });
        }
        let batch = self.0.last_mut().expect("a batch was just ensured");
        batch.text.push(if cell.c == '\t' { ' ' } else { cell.c });
        batch.text.extend(cell.zerowidth().into_iter().flatten());
        batch.columns += if wide { 2 } else { 1 };
        batch.sealed = wide;
    }
}

fn text_style(cell: &Cell, foreground: Hsla, colors: &TerminalColors, overrides: &Colors) -> TextStyle {
    let flags = cell.flags;
    let underline = flags.intersects(Flags::ALL_UNDERLINES).then(|| UnderlineStyle {
        thickness: px(1.),
        color: Some(cell.underline_color().map_or(foreground, |color| to_hsla(colors.resolve(color, overrides)))),
        wavy: flags.contains(Flags::UNDERCURL),
    });
    TextStyle {
        color: foreground,
        bold: flags.contains(Flags::BOLD),
        italic: flags.contains(Flags::ITALIC),
        underline,
        strikethrough: flags.contains(Flags::STRIKEOUT),
    }
}

impl Element for TerminalElement {
    type RequestLayoutState = ();
    type PrepaintState = LayoutState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let typeface = Typeface::new(window, cx);
        let colors = TerminalColors::for_appearance(theme::palette(cx).dark);
        let grid = GridGeometry::fit(bounds, typeface.cell);
        self.view.update(cx, |view, _| view.set_geometry(grid.size, grid.cell));

        let focused = self.focus.is_focused(window);
        let term = self.view.read(cx).term();
        let cells = Cells::collect(term, colors);
        let cursor = CursorLayout::new(term, colors, &grid, focused, &typeface, window);
        let rects = cells
            .backgrounds
            .0
            .into_iter()
            .chain(cells.selection.0)
            .map(|span| (grid.cell_bounds(span.line, span.column, span.columns), span.color))
            .collect();
        let lines = cells
            .text
            .0
            .into_iter()
            .map(|batch| {
                let origin = grid.cell_bounds(batch.line, batch.column, batch.columns).origin;
                (origin, typeface.shape(batch.text.trim_end_matches(' ').to_string(), &batch.style, window))
            })
            .collect();

        LayoutState {
            hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
            grid,
            mouse_mode: term.mode().intersects(TermMode::MOUSE_MODE),
            background: term.colors()[NamedColor::Background].map(to_hsla),
            rects,
            lines,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        layout: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let line_height = layout.grid.line_height();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            window.set_cursor_style(
                if layout.mouse_mode { CursorStyle::Arrow } else { CursorStyle::IBeam },
                &layout.hitbox,
            );
            if let Some(background) = layout.background {
                window.paint_quad(fill(bounds, background));
            }
            for (rect, color) in &layout.rects {
                window.paint_quad(fill(*rect, *color));
            }
            for (origin, line) in &layout.lines {
                line.paint(*origin, line_height, TextAlign::Left, None, window, cx).ok();
            }
            if let Some(cursor) = &layout.cursor {
                cursor.paint(line_height, window, cx);
            }
        });
        self.register_mouse_listeners(layout, window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::index::Line;

    fn geometry() -> GridGeometry {
        GridGeometry {
            origin: point(px(10.), px(20.)),
            cell: size(px(8.), px(16.)),
            size: GridSize { columns: 10, lines: 5 },
        }
    }

    #[test]
    fn maps_positions_to_cells() {
        let grid = geometry();
        assert_eq!(grid.cell(point(px(10.), px(20.))), GridPoint::new(0, Column(0)));
        assert_eq!(grid.cell(point(px(35.), px(53.))), GridPoint::new(2, Column(3)));
        assert_eq!(grid.cell(point(px(0.), px(0.))), GridPoint::new(0, Column(0)));
        assert_eq!(grid.cell(point(px(500.), px(500.))), GridPoint::new(4, Column(9)));
    }

    #[test]
    fn selection_points_track_cell_halves_and_scrollback() {
        let grid = geometry();
        assert_eq!(grid.point(point(px(19.), px(21.)), 0), (GridPoint::new(Line(0), Column(1)), Side::Left));
        assert_eq!(grid.point(point(px(23.), px(21.)), 0), (GridPoint::new(Line(0), Column(1)), Side::Right));
        assert_eq!(grid.point(point(px(23.), px(37.)), 3), (GridPoint::new(Line(-2), Column(1)), Side::Right));
        assert_eq!(grid.point(point(px(500.), px(30.)), 0), (GridPoint::new(Line(0), Column(9)), Side::Right));
        assert_eq!(grid.point(point(px(0.), px(30.)), 0), (GridPoint::new(Line(0), Column(0)), Side::Left));
        assert_eq!(grid.point(point(px(50.), px(0.)), 0), (GridPoint::new(Line(0), Column(0)), Side::Left));
        assert_eq!(grid.point(point(px(50.), px(500.)), 0), (GridPoint::new(Line(4), Column(9)), Side::Right));
    }

    fn cell(c: char, flags: Flags) -> Cell {
        Cell { c, flags, ..Cell::default() }
    }

    fn style(color: u32) -> TextStyle {
        TextStyle {
            color: gpui_kit::rgb(color).into(),
            bold: false,
            italic: false,
            underline: None,
            strikethrough: false,
        }
    }

    #[test]
    fn batches_join_runs_and_skip_padding() {
        let mut batches = TextBatches::default();
        for (column, c) in "ls  -la".chars().enumerate() {
            batches.push(0, column, &cell(c, Flags::empty()), style(0xffffff));
        }
        batches.push(0, 7, &cell(' ', Flags::empty()), style(0xffffff));
        batches.push(0, 10, &cell('x', Flags::empty()), style(0xffffff));
        batches.push(1, 0, &cell(' ', Flags::empty()), style(0xffffff));
        batches.push(1, 1, &cell('a', Flags::empty()), style(0xff0000));
        batches.push(1, 2, &cell('b', Flags::empty()), style(0x00ff00));
        let texts: Vec<_> = batches.0.iter().map(|batch| (batch.line, batch.column, batch.text.as_str())).collect();
        assert_eq!(texts, [(0, 0, "ls  -la "), (0, 10, "x"), (1, 1, "a"), (1, 2, "b")]);
    }

    #[test]
    fn wide_characters_end_their_batch() {
        let mut batches = TextBatches::default();
        batches.push(0, 0, &cell('a', Flags::empty()), style(0xffffff));
        batches.push(0, 1, &cell('日', Flags::WIDE_CHAR), style(0xffffff));
        batches.push(0, 3, &cell('b', Flags::empty()), style(0xffffff));
        let texts: Vec<_> = batches.0.iter().map(|batch| (batch.column, batch.columns, batch.text.as_str())).collect();
        assert_eq!(texts, [(0, 1, "a"), (1, 2, "日"), (3, 1, "b")]);
    }

    #[test]
    fn spans_merge_adjacent_cells_of_one_color() {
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
