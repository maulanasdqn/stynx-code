mod keyboard;
mod output;
mod pointer;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Point as GridPoint;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::Processor;
use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Render, Size, Styled as _, Subscription, Task, Window, div, px,
};

use super::element::TerminalElement;
use super::pty::Pty;
pub use output::EventQueue;

const SCROLLBACK: usize = 5000;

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

pub enum TerminalEvent {
    TitleChanged,
    Exited,
}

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
            _pump: Self::spawn_output_task(output, cx),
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

    #[cfg(feature = "dev-screenshot")]
    pub fn read_screen_text(&self) -> String {
        use alacritty_terminal::index::{Column, Line};
        let last_line = i32::try_from(self.term.screen_lines()).unwrap_or(1) - 1;
        let last_column = self.term.columns().saturating_sub(1);
        let start = GridPoint::new(Line(0), Column(0));
        let end = GridPoint::new(Line(last_line), Column(last_column));
        self.term.bounds_to_string(start, end)
    }

    pub fn set_geometry(&mut self, size: GridSize, cell: Size<Pixels>) {
        self.cell = cell;
        if size != self.size {
            self.size = size;
            self.term.resize(size);
            self.pty.resize(size);
        }
    }

    fn focus_changed(&mut self, focused: bool, cx: &mut Context<Self>) {
        self.term.is_focused = focused;
        if self.term.mode().contains(TermMode::FOCUS_IN_OUT) {
            self.pty.write(if focused { b"\x1b[I" } else { b"\x1b[O" });
        }
        cx.notify();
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
            .on_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::select_all))
            .child(TerminalElement::new(cx.entity(), self.focus.clone()))
    }
}
