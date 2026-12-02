mod registry;
mod shells;

pub use registry::{ShellCallbacks, ShellRequest, TerminalRegistry, TerminalSize};
pub use shells::detect_shell;
