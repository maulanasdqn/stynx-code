use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::{ClipboardItem, Context, Task};

use super::super::colors::TerminalColors;
use super::{TerminalEvent, TerminalView};
use crate::ui::theme;

const BATCH_WINDOW: Duration = Duration::from_millis(4);
const MAX_BATCH: usize = 1 << 20;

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

impl TerminalView {
    pub(super) fn spawn_output_task(mut output: UnboundedReceiver<Vec<u8>>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while let Some(mut bytes) = output.next().await {
                while bytes.len() < MAX_BATCH
                    && let Ok(more) = output.try_recv()
                {
                    bytes.extend_from_slice(&more);
                }
                if this.update(cx, |view, cx| view.parse_output(&bytes, cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(BATCH_WINDOW).await;
            }
            let _ = this.update(cx, |view, cx| view.on_exited(cx));
        })
    }

    fn parse_output(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        self.parser.advance(&mut self.term, bytes);
        self.on_parsed(cx);
    }

    fn on_parsed(&mut self, cx: &mut Context<Self>) {
        for event in self.events.take() {
            self.on_event(event, cx);
        }
        self.sync_flush = self.parser.sync_timeout().sync_timeout().map(|deadline| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(deadline.saturating_duration_since(Instant::now())).await;
                let _ = this.update(cx, |view, cx| {
                    view.parser.stop_sync(&mut view.term);
                    view.on_parsed(cx);
                });
            })
        });
        cx.notify();
    }

    fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::PtyWrite(text) => self.pty.write(text.as_bytes()),
            Event::Title(title) => self.set_title(Some(title), cx),
            Event::ResetTitle => self.set_title(None, cx),
            Event::ClipboardStore(_, text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Event::ColorRequest(index, format) => {
                let colors = TerminalColors::from_appearance(theme::get_palette(cx).dark);
                self.pty.write(format(colors.resolve_indexed(index, self.term.colors())).as_bytes());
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

    fn on_exited(&mut self, cx: &mut Context<Self>) {
        self.exited = true;
        cx.emit(TerminalEvent::Exited);
        cx.notify();
    }
}
