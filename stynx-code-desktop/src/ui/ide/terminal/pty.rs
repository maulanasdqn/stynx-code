use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use futures::channel::mpsc::{self, UnboundedReceiver};

use super::view::GridSize;
use crate::application::terminal::manager::TerminalManager;

/// One shell process in the panel's shared [`TerminalManager`].
pub struct Pty {
    manager: Rc<RefCell<TerminalManager>>,
    id: u32,
}

impl Pty {
    /// Starts the login shell in `cwd`. Its output arrives on the returned
    /// channel, which closes when the shell exits.
    pub fn spawn(
        manager: &Rc<RefCell<TerminalManager>>,
        cwd: &Path,
        size: GridSize,
    ) -> Result<(Self, UnboundedReceiver<Vec<u8>>), String> {
        let (output, receiver) = mpsc::unbounded();
        let exit = output.clone();
        let id = manager.borrow_mut().open(
            None,
            cwd,
            size.columns_u16(),
            size.lines_u16(),
            move |bytes| {
                let _ = output.unbounded_send(bytes);
            },
            move || exit.close_channel(),
        )?;
        Ok((Self { manager: manager.clone(), id }, receiver))
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn write(&self, bytes: &[u8]) {
        let _ = self.manager.borrow().write(self.id, bytes);
    }

    pub fn resize(&self, size: GridSize) {
        let _ = self.manager.borrow().resize(self.id, size.columns_u16(), size.lines_u16());
    }
}
