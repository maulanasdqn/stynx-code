use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::Point as GridPoint;
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use gpui_kit::{Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollEvent};

use super::super::element::GridGeometry;
use super::super::keys;
use super::super::mouse::{MouseReport, encode_mouse_report};
use super::TerminalView;

impl TerminalView {
    fn should_report_mouse(&self, modifiers: &Modifiers) -> bool {
        self.term.mode().intersects(TermMode::MOUSE_MODE) && !modifiers.shift
    }

    fn report(&mut self, report: MouseReport, cell: GridPoint<usize>, modifiers: Modifiers) {
        self.reported_cell = Some(cell);
        if let Some(bytes) = encode_mouse_report(report, cell.column.0, cell.line, modifiers, *self.term.mode()) {
            self.pty.write(&bytes);
        }
    }

    pub fn on_mouse_down(&mut self, event: &MouseDownEvent, grid: &GridGeometry, cx: &mut Context<Self>) {
        if self.should_report_mouse(&event.modifiers) {
            self.report(MouseReport::Press(event.button), grid.compute_cell(event.position), event.modifiers);
            return;
        }
        if event.button != MouseButton::Left {
            return;
        }
        let (point, side) = grid.compute_point(event.position, self.term.grid().display_offset());
        match self.term.selection.as_mut() {
            Some(selection) if event.modifiers.shift => selection.update(point, side),
            _ => {
                let kind = match event.click_count {
                    2 => SelectionType::Semantic,
                    3.. => SelectionType::Lines,
                    _ if event.modifiers.alt => SelectionType::Block,
                    _ => SelectionType::Simple,
                };
                self.term.selection = Some(Selection::new(kind, point, side));
            }
        }
        self.selecting = true;
        cx.notify();
    }

    pub fn on_mouse_move(&mut self, event: &MouseMoveEvent, grid: &GridGeometry, hovered: bool, cx: &mut Context<Self>) {
        if self.selecting {
            let (point, side) = grid.compute_point(event.position, self.term.grid().display_offset());
            if event.pressed_button == Some(MouseButton::Left)
                && let Some(selection) = self.term.selection.as_mut()
            {
                selection.update(point, side);
                cx.notify();
            }
            return;
        }
        if !hovered || !self.should_report_mouse(&event.modifiers) {
            return;
        }
        let cell = grid.compute_cell(event.position);
        if self.reported_cell != Some(cell) {
            let report = event.pressed_button.map_or(MouseReport::Motion, MouseReport::Drag);
            self.report(report, cell, event.modifiers);
        }
    }

    pub fn on_mouse_up(&mut self, event: &MouseUpEvent, grid: &GridGeometry, hovered: bool, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.selecting) {
            if self.term.selection.as_ref().is_some_and(Selection::is_empty) {
                self.term.selection = None;
            }
            cx.notify();
        } else if hovered && self.should_report_mouse(&event.modifiers) {
            self.report(MouseReport::Release(event.button), grid.compute_cell(event.position), event.modifiers);
        }
    }

    pub fn scroll(&mut self, event: &ScrollEvent, grid: &GridGeometry, cx: &mut Context<Self>) {
        let line_height = grid.line_height();
        self.scroll_remainder += event.delta.pixel_delta(line_height).y;
        let lines = (self.scroll_remainder / line_height) as i32;
        if lines == 0 {
            return;
        }
        self.scroll_remainder -= line_height * lines as f32;
        let mode = *self.term.mode();
        if self.should_report_mouse(&event.modifiers) {
            let report = if lines > 0 { MouseReport::WheelUp } else { MouseReport::WheelDown };
            let cell = grid.compute_cell(event.position);
            for _ in 0..lines.unsigned_abs() {
                self.report(report, cell, event.modifiers);
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            self.pty.write(&keys::scroll_arrow(lines > 0, mode).repeat(lines.unsigned_abs() as usize));
        } else {
            self.term.scroll_display(Scroll::Delta(lines));
            cx.notify();
        }
    }
}
