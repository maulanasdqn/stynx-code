mod cells;
mod coordinates;
mod cursor;
mod text;

use alacritty_terminal::term::TermMode;
use alacritty_terminal::vte::ansi::NamedColor;
use gpui_kit::{
    App, Bounds, ContentMask, CursorStyle, DispatchPhase, Element, ElementId, Entity, FocusHandle, GlobalElementId,
    Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, ScrollEvent, ShapedLine, Style, TextAlign, Window, fill, relative,
};

use super::colors::{TerminalColors, to_hsla};
use super::view::TerminalView;
use crate::ui::theme;
use cells::{Cells, Spans};
pub use coordinates::GridGeometry;
use cursor::CursorLayout;
use text::Typeface;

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
                    view.update(cx, |view, cx| view.on_mouse_down(event, &grid, cx));
                    cx.stop_propagation();
                }
            }
        });
        window.on_mouse_event({
            let (view, hitbox) = (self.view.clone(), layout.hitbox.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    let hovered = hitbox.is_hovered(window);
                    view.update(cx, |view, cx| view.on_mouse_move(event, &grid, hovered, cx));
                }
            }
        });
        window.on_mouse_event({
            let (view, hitbox) = (self.view.clone(), layout.hitbox.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    let hovered = hitbox.is_hovered(window);
                    view.update(cx, |view, cx| view.on_mouse_up(event, &grid, hovered, cx));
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

impl Element for TerminalElement {
    type RequestLayoutState = ();
    type PrepaintState = LayoutState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    // ste-ignore: C3.1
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

    // ste-ignore: C3.1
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
        let colors = TerminalColors::from_appearance(theme::get_palette(cx).dark);
        let grid = GridGeometry::from_bounds(bounds, typeface.cell);
        self.view.update(cx, |view, _| view.set_geometry(grid.size, grid.cell));

        let focused = self.focus.is_focused(window);
        let term = self.view.read(cx).term();
        let cells = Cells::from_term(term, colors);
        let cursor = CursorLayout::new(term, colors, &grid, focused, &typeface, window);
        let rects = build_rects(cells.backgrounds, cells.selection, &grid);
        let lines = cells
            .text
            .0
            .into_iter()
            .map(|batch| {
                let origin = grid.compute_cell_bounds(batch.line, batch.column, batch.columns).origin;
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

fn build_rects(backgrounds: Spans, selection: Spans, grid: &GridGeometry) -> Vec<(Bounds<Pixels>, Hsla)> {
    backgrounds
        .0
        .into_iter()
        .chain(selection.0)
        .map(|span| (grid.compute_cell_bounds(span.line, span.column, span.columns), span.color))
        .collect()
}
