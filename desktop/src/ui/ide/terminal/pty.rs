use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use futures::channel::mpsc::{self, UnboundedReceiver};
use stynx_remote::terminal::{ShellCallbacks, ShellRequest, TerminalRegistry, TerminalSize};

use super::view::GridSize;

pub struct Pty {
    registry: Rc<RefCell<TerminalRegistry>>,
    id: u32,
}

fn build_size(size: GridSize) -> TerminalSize {
    TerminalSize { columns: size.columns_u16(), lines: size.lines_u16() }
}

impl Pty {
    pub fn spawn(
        registry: &Rc<RefCell<TerminalRegistry>>,
        cwd: &Path,
        size: GridSize,
    ) -> Result<(Self, UnboundedReceiver<Vec<u8>>), String> {
        let (output, receiver) = mpsc::unbounded();
        let exit = output.clone();
        let request = ShellRequest { shell: None, cwd, size: build_size(size) };
        let callbacks = ShellCallbacks {
            on_output: move |bytes| {
                let _ = output.unbounded_send(bytes);
            },
            on_exit: move || exit.close_channel(),
        };
        let id = registry.borrow_mut().open(request, callbacks)?;
        Ok((Self { registry: registry.clone(), id }, receiver))
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn write(&self, bytes: &[u8]) {
        let _ = self.registry.borrow().write(self.id, bytes);
    }

    pub fn resize(&self, size: GridSize) {
        let _ = self.registry.borrow().resize(self.id, &build_size(size));
    }
}
