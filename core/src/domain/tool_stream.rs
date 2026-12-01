use tokio::sync::mpsc;

tokio::task_local! {
    pub static TOOL_STREAM: mpsc::UnboundedSender<String>;
}

pub fn emit(chunk: impl Into<String>) {
    let _ = TOOL_STREAM.try_with(|tx| tx.send(chunk.into()));
}
