use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use futures::channel::mpsc::{self, UnboundedReceiver};
use stynx_remote::terminal::{ShellCallbacks, ShellRequest, TerminalRegistry, TerminalSize};
use stynx_remote::{MachineLink, TerminalSink};

use super::view::GridSize;

pub enum Pty {
    Local { registry: Rc<RefCell<TerminalRegistry>>, id: u32 },
    Remote { link: Arc<MachineLink>, id: u32 },
}

pub struct RemoteWatch {
    pub pty: Pty,
    pub output: UnboundedReceiver<Vec<u8>>,
    pub sink: TerminalSink,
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
        Ok((Self::Local { registry: registry.clone(), id }, receiver))
    }

    pub fn build_remote(link: Arc<MachineLink>, id: u32) -> RemoteWatch {
        let (output, receiver) = mpsc::unbounded();
        let exit = output.clone();
        let sink = TerminalSink {
            on_output: Box::new(move |bytes| {
                let _ = output.unbounded_send(bytes);
            }),
            on_exit: Box::new(move || exit.close_channel()),
        };
        RemoteWatch { pty: Self::Remote { link, id }, output: receiver, sink }
    }

    pub fn id(&self) -> u32 {
        match self {
            Self::Local { id, .. } | Self::Remote { id, .. } => *id,
        }
    }

    pub fn write(&self, bytes: &[u8]) {
        match self {
            Self::Local { registry, id } => drop(registry.borrow().write(*id, bytes)),
            Self::Remote { link, id } => link.write_terminal(*id, bytes),
        }
    }

    pub fn resize(&self, size: GridSize) {
        match self {
            Self::Local { registry, id } => drop(registry.borrow().resize(*id, &build_size(size))),
            Self::Remote { link, id } => link.resize_terminal(*id, &build_size(size)),
        }
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        if let Self::Remote { link, id } = self {
            link.unwatch_terminal(*id);
        }
    }
}
