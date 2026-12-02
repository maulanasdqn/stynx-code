use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use tokio::sync::watch;

const OUTPUT_LIMIT: usize = 1 << 20;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct OutputMark {
    pub end: u64,
    pub is_exited: bool,
}

#[derive(Default)]
struct ByteWindow {
    bytes: VecDeque<u8>,
    start: u64,
}

pub(super) struct TerminalOutput {
    window: Mutex<ByteWindow>,
    mark: watch::Sender<OutputMark>,
}

impl Default for TerminalOutput {
    fn default() -> Self {
        let (mark, _) = watch::channel(OutputMark::default());
        Self { window: Mutex::default(), mark }
    }
}

impl TerminalOutput {
    fn lock(&self) -> MutexGuard<'_, ByteWindow> {
        self.window.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn append(&self, chunk: &[u8]) {
        let end = {
            let mut window = self.lock();
            window.bytes.extend(chunk);
            let excess = window.bytes.len().saturating_sub(OUTPUT_LIMIT);
            window.bytes.drain(..excess);
            window.start += excess as u64;
            window.start + window.bytes.len() as u64
        };
        self.mark.send_modify(|mark| mark.end = end);
    }

    pub fn mark_exited(&self) {
        self.mark.send_modify(|mark| mark.is_exited = true);
    }

    pub fn is_exited(&self) -> bool {
        self.mark.borrow().is_exited
    }

    pub fn subscribe(&self) -> watch::Receiver<OutputMark> {
        self.mark.subscribe()
    }

    pub fn read_from(&self, offset: u64, limit: usize) -> (u64, Vec<u8>) {
        let window = self.lock();
        let from = offset.max(window.start);
        let skip = usize::try_from(from - window.start).unwrap_or(usize::MAX).min(window.bytes.len());
        let until = skip.saturating_add(limit).min(window.bytes.len());
        (from, window.bytes.range(skip..until).copied().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_keeps_the_newest_bytes_and_their_offsets() {
        let output = TerminalOutput::default();
        output.append(b"hello ");
        output.append(b"world");
        assert_eq!(output.read_from(0, 5), (0, b"hello".to_vec()));
        assert_eq!(output.read_from(6, 64), (6, b"world".to_vec()));
        assert_eq!(output.subscribe().borrow().end, 11);
        let flood = vec![b'x'; OUTPUT_LIMIT];
        output.append(&flood);
        let (from, bytes) = output.read_from(0, 4);
        assert_eq!(from, 11);
        assert_eq!(bytes, b"xxxx");
    }
}
