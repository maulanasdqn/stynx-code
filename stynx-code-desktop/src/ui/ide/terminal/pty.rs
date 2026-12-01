use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use futures::channel::mpsc::{self, UnboundedReceiver};

use super::view::GridSize;
use crate::application::terminal::manager::TerminalRegistry;

pub struct Pty {
    registry: Rc<RefCell<TerminalRegistry>>,
    id: u32,
}

impl Pty {
    pub fn spawn(
        registry: &Rc<RefCell<TerminalRegistry>>,
        cwd: &Path,
        size: GridSize,
    ) -> Result<(Self, UnboundedReceiver<Vec<u8>>), String> {
        let (output, receiver) = mpsc::unbounded();
        let exit = output.clone();
        let id = registry.borrow_mut().open(
            None,
            cwd,
            size.columns_u16(),
            size.lines_u16(),
            move |bytes| {
                let _ = output.unbounded_send(bytes);
            },
            move || exit.close_channel(),
        )?;
        Ok((Self { registry: registry.clone(), id }, receiver))
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn write(&self, bytes: &[u8]) {
        let _ = self.registry.borrow().write(self.id, bytes);
    }

    pub fn resize(&self, size: GridSize) {
        let _ = self.registry.borrow().resize(self.id, size.columns_u16(), size.lines_u16());
    }
}
