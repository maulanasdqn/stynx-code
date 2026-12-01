use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

/// The engine, its tools and its providers are written against tokio, while
/// GPUI drives the window with its own executor. One multi-threaded tokio
/// runtime hosts every engine-side future; GPUI tasks await the returned
/// `JoinHandle`, which is executor-agnostic.
pub fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        Builder::new_multi_thread()
            .enable_all()
            .thread_name("stynx-engine")
            .build()
            .expect("failed to start the tokio runtime")
    })
}

pub fn spawn<F>(future: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    runtime().spawn(future)
}

pub fn spawn_blocking<F, R>(work: F) -> JoinHandle<R>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    runtime().spawn_blocking(work)
}

/// Runs `future` on tokio and flattens the join error into the task's own
/// `Result<T, String>`, the error shape every desktop operation reports.
pub async fn run<F, T>(future: F) -> Result<T, String>
where
    F: Future<Output = Result<T, String>> + Send + 'static,
    T: Send + 'static,
{
    spawn(future).await.map_err(|error| error.to_string())?
}

/// Blocking counterpart of [`run`], for filesystem and git work.
pub async fn blocking<F, T>(work: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    spawn_blocking(work).await.map_err(|error| error.to_string())?
}
