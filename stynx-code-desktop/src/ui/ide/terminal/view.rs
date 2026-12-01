use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point as GridPoint, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::Processor;
use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::component::input::{Copy, Paste, SelectAll};
use gpui_kit::{
    App, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    KeyDownEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels,
    Render, ScrollEvent, Size, Styled as _, Subscription, Task, Window, div, px,
};

use super::colors::TerminalColors;
use super::element::{GridGeometry, TerminalElement};
use super::keys::{self, ClipboardShortcut};
use super::mouse::{MouseReport, mouse_report};
use super::pty::Pty;
use crate::ui::theme;

const SCROLLBACK: usize = 5000;
const BATCH_WINDOW: Duration = Duration::from_millis(4);
const MAX_BATCH: usize = 1 << 20;

/// Terminal dimensions in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridSize {
    pub columns: usize,
    pub lines: usize,
}

impl GridSize {
    pub fn columns_u16(self) -> u16 {
        u16::try_from(self.columns).unwrap_or(u16::MAX)
    }

    pub fn lines_u16(self) -> u16 {
        u16::try_from(self.lines).unwrap_or(u16::MAX)
    }
}

impl Default for GridSize {
    fn default() -> Self {
        Self { columns: 80, lines: 24 }
    }
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

/// Collects the emulator's requests while it parses a chunk of output; the
/// view answers them once the chunk is processed.
#[derive(Clone, Default)]
pub struct EventQueue(Rc<RefCell<Vec<Event>>>);

impl EventQueue {
    fn take(&self) -> Vec<Event> {
        std::mem::take(&mut self.0.borrow_mut())
    }
}

impl EventListener for EventQueue {
    fn send_event(&self, event: Event) {
        if matches!(
            event,
            Event::PtyWrite(_)
                | Event::Title(_)
                | Event::ResetTitle
                | Event::ClipboardStore(..)
                | Event::ColorRequest(..)
                | Event::TextAreaSizeRequest(_)
        ) {
            self.0.borrow_mut().push(event);
        }
    }
}

pub enum TerminalEvent {
    TitleChanged,
    Exited,
}

/// One shell: the alacritty emulator fed by its PTY, plus keyboard, mouse
/// and clipboard handling. [`TerminalElement`] draws it.
pub struct TerminalView {
    term: Term<EventQueue>,
    parser: Processor,
    events: EventQueue,
    pty: Pty,
    focus: FocusHandle,
    size: GridSize,
    cell: Size<Pixels>,
    title: Option<String>,
    exited: bool,
    selecting: bool,
    reported_cell: Option<GridPoint<usize>>,
    scroll_remainder: Pixels,
    sync_flush: Option<Task<()>>,
    _pump: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TerminalEvent> for TerminalView {}

impl TerminalView {
    pub fn new(pty: Pty, output: UnboundedReceiver<Vec<u8>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let events = EventQueue::default();
        let size = GridSize::default();
        let config = Config { scrolling_history: SCROLLBACK, ..Config::default() };
        let subscriptions = vec![
            cx.on_focus(&focus, window, |this, _, cx| this.focus_changed(true, cx)),
            cx.on_blur(&focus, window, |this, _, cx| this.focus_changed(false, cx)),
            cx.on_focus_lost(window, |this, window, cx| {
                if this.term.is_focused
                    && let Some(target) = window.focus_lost_restore_target(cx)
                {
                    target.focus(window, cx);
                }
            }),
        ];
        Self {
            term: Term::new(config, &size, events.clone()),
            parser: Processor::new(),
            events,
            pty,
            focus,
            size,
            cell: Size::default(),
            title: None,
            exited: false,
            selecting: false,
            reported_cell: None,
            scroll_remainder: px(0.),
            sync_flush: None,
            _pump: Self::pump(output, cx),
            _subscriptions: subscriptions,
        }
    }

    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn exited(&self) -> bool {
        self.exited
    }

    pub fn term(&self) -> &Term<EventQueue> {
        &self.term
    }

    /// Keeps the emulator and the PTY at the size the element laid out.
    pub fn set_geometry(&mut self, size: GridSize, cell: Size<Pixels>) {
        self.cell = cell;
        if size != self.size {
            self.size = size;
            self.term.resize(size);
            self.pty.resize(size);
        }
    }

    /// Reads PTY output in batches: whatever arrived together is parsed in
    /// one update, then the pump yields briefly so bursts coalesce per frame.
    fn pump(mut output: UnboundedReceiver<Vec<u8>>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while let Some(mut bytes) = output.next().await {
                while bytes.len() < MAX_BATCH
                    && let Ok(more) = output.try_recv()
                {
                    bytes.extend_from_slice(&more);
                }
                if this.update(cx, |view, cx| view.advance(&bytes, cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(BATCH_WINDOW).await;
            }
            let _ = this.update(cx, |view, cx| view.exit(cx));
        })
    }

    fn advance(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        self.parser.advance(&mut self.term, bytes);
        self.after_parse(cx);
    }

    /// Answers queued emulator requests and, while a synchronized update is
    /// buffering, makes sure it is flushed once its timeout passes.
    fn after_parse(&mut self, cx: &mut Context<Self>) {
        for event in self.events.take() {
            self.handle_event(event, cx);
        }
        self.sync_flush = self.parser.sync_timeout().sync_timeout().map(|deadline| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(deadline.saturating_duration_since(Instant::now())).await;
                let _ = this.update(cx, |view, cx| {
                    view.parser.stop_sync(&mut view.term);
                    view.after_parse(cx);
                });
            })
        });
        cx.notify();
    }

    fn handle_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::PtyWrite(text) => self.pty.write(text.as_bytes()),
            Event::Title(title) => self.set_title(Some(title), cx),
            Event::ResetTitle => self.set_title(None, cx),
            Event::ClipboardStore(_, text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Event::ColorRequest(index, format) => {
                let colors = TerminalColors::for_appearance(theme::palette(cx).dark);
                self.pty.write(format(colors.indexed(index, self.term.colors())).as_bytes());
            }
            Event::TextAreaSizeRequest(format) => {
                let size = WindowSize {
                    num_lines: self.size.lines_u16(),
                    num_cols: self.size.columns_u16(),
                    cell_width: f32::from(self.cell.width) as u16,
                    cell_height: f32::from(self.cell.height) as u16,
                };
                self.pty.write(format(size).as_bytes());
            }
            _ => {}
        }
    }

    fn set_title(&mut self, title: Option<String>, cx: &mut Context<Self>) {
        if self.title != title {
            self.title = title;
            cx.emit(TerminalEvent::TitleChanged);
        }
    }

    fn exit(&mut self, cx: &mut Context<Self>) {
        self.exited = true;
        cx.emit(TerminalEvent::Exited);
        cx.notify();
    }

    fn focus_changed(&mut self, focused: bool, cx: &mut Context<Self>) {
        self.term.is_focused = focused;
        if self.term.mode().contains(TermMode::FOCUS_IN_OUT) {
            self.pty.write(if focused { b"\x1b[I" } else { b"\x1b[O" });
        }
        cx.notify();
    }

    /// Sends user input to the shell and jumps back to the live screen.
    fn input(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        if self.exited {
            return;
        }
        self.term.scroll_display(Scroll::Bottom);
        self.pty.write(bytes);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match keys::clipboard_shortcut(&event.keystroke) {
            Some(ClipboardShortcut::Copy) => {
                self.copy_selection(cx);
            }
            Some(ClipboardShortcut::Paste) => self.paste_clipboard(cx),
            None => match keys::key_bytes(&event.keystroke, *self.term.mode(), window.capslock().on) {
                Some(bytes) => self.input(&bytes, cx),
                None => return,
            },
        }
        cx.stop_propagation();
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.copy_selection(cx) {
            cx.propagate();
        }
    }

    fn copy_selection(&self, cx: &mut App) -> bool {
        let Some(text) = self.term.selection_to_string().filter(|text| !text.is_empty()) else {
            return false;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }

    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        self.paste_clipboard(cx);
    }

    fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else { return };
        let bytes = keys::paste_bytes(&text, self.term.mode().contains(TermMode::BRACKETED_PASTE));
        self.input(&bytes, cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        let start = GridPoint::new(self.term.topmost_line(), Column(0));
        let mut selection = Selection::new(SelectionType::Lines, start, Side::Left);
        selection.update(GridPoint::new(self.term.bottommost_line(), self.term.last_column()), Side::Right);
        self.term.selection = Some(selection);
        cx.notify();
    }

    /// Whether mouse events go to the program instead of selecting text.
    /// Holding Shift always selects.
    fn reports_mouse(&self, modifiers: &Modifiers) -> bool {
        self.term.mode().intersects(TermMode::MOUSE_MODE) && !modifiers.shift
    }

    fn report(&mut self, report: MouseReport, cell: GridPoint<usize>, modifiers: Modifiers) {
        self.reported_cell = Some(cell);
        if let Some(bytes) = mouse_report(report, cell.column.0, cell.line, modifiers, *self.term.mode()) {
            self.pty.write(&bytes);
        }
    }

    pub fn mouse_down(&mut self, event: &MouseDownEvent, grid: &GridGeometry, cx: &mut Context<Self>) {
        if self.reports_mouse(&event.modifiers) {
            self.report(MouseReport::Press(event.button), grid.cell(event.position), event.modifiers);
            return;
        }
        if event.button != MouseButton::Left {
            return;
        }
        let (point, side) = grid.point(event.position, self.term.grid().display_offset());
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

    pub fn mouse_move(&mut self, event: &MouseMoveEvent, grid: &GridGeometry, hovered: bool, cx: &mut Context<Self>) {
        if self.selecting {
            let (point, side) = grid.point(event.position, self.term.grid().display_offset());
            if event.pressed_button == Some(MouseButton::Left)
                && let Some(selection) = self.term.selection.as_mut()
            {
                selection.update(point, side);
                cx.notify();
            }
            return;
        }
        if !hovered || !self.reports_mouse(&event.modifiers) {
            return;
        }
        let cell = grid.cell(event.position);
        if self.reported_cell != Some(cell) {
            let report = event.pressed_button.map_or(MouseReport::Motion, MouseReport::Drag);
            self.report(report, cell, event.modifiers);
        }
    }

    pub fn mouse_up(&mut self, event: &MouseUpEvent, grid: &GridGeometry, hovered: bool, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.selecting) {
            if self.term.selection.as_ref().is_some_and(Selection::is_empty) {
                self.term.selection = None;
            }
            cx.notify();
        } else if hovered && self.reports_mouse(&event.modifiers) {
            self.report(MouseReport::Release(event.button), grid.cell(event.position), event.modifiers);
        }
    }

    /// Wheel input scrolls the scrollback, is reported to programs tracking
    /// the mouse, or becomes arrow keys in full-screen programs that do not.
    pub fn scroll(&mut self, event: &ScrollEvent, grid: &GridGeometry, cx: &mut Context<Self>) {
        let line_height = grid.line_height();
        self.scroll_remainder += event.delta.pixel_delta(line_height).y;
        let lines = (self.scroll_remainder / line_height) as i32;
        if lines == 0 {
            return;
        }
        self.scroll_remainder -= line_height * lines as f32;
        let mode = *self.term.mode();
        if self.reports_mouse(&event.modifiers) {
            let report = if lines > 0 { MouseReport::WheelUp } else { MouseReport::WheelDown };
            let cell = grid.cell(event.position);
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

impl Focusable for TerminalView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TerminalView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("Terminal")
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(cx.listener(Self::key_down))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::select_all))
            .child(TerminalElement::new(cx.entity(), self.focus.clone()))
    }
}
