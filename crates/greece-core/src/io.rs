//! Async bridge between tokio workers and the GPUI main thread.
//!
//! [`Io`] owns a tokio runtime. [`Io::spawn`] runs a `Send` future on that
//! runtime and then applies its result on the main thread through the GPUI
//! app context. The returned [`Task`] cancels both the main-thread callback
//! and the tokio work when dropped.

use futures::FutureExt;
use gpui::{App, Global, Task};
use std::any::Any;
use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use tokio::sync::oneshot;

/// Background executor handle used by `cx.io().spawn(...)`.
#[derive(Clone)]
pub struct Io {
    executor: Arc<tokio::runtime::Runtime>,
}

impl Default for Io {
    fn default() -> Self {
        Self::new()
    }
}

impl Io {
    /// Creates an async bridge backed by a multi-thread tokio runtime.
    pub fn new() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("greece: failed to create tokio runtime");
        Self {
            executor: Arc::new(runtime),
        }
    }

    /// Creates an async bridge from an existing runtime.
    pub fn from_runtime(runtime: Arc<tokio::runtime::Runtime>) -> Self {
        Self { executor: runtime }
    }

    /// Returns the registered async bridge.
    pub fn global(cx: &App) -> Self {
        cx.global::<Self>().clone()
    }

    /// Returns the underlying tokio runtime.
    pub fn executor(&self) -> &Arc<tokio::runtime::Runtime> {
        &self.executor
    }

    /// Runs `future` on tokio and applies its result on the main thread.
    ///
    /// The returned task must be held by the caller. Dropping it cancels the
    /// pending callback and aborts the tokio task.
    pub fn spawn<F, R>(
        &self,
        future: F,
        cx: &mut App,
        apply: impl FnOnce(R, &mut App) + 'static,
    ) -> Task<()>
    where
        F: Future<Output = R> + Send + 'static,
        R: Send + 'static,
    {
        let runtime = self.executor.clone();
        let async_cx = cx.to_async();
        let (sender, receiver) = oneshot::channel::<R>();

        let join = runtime.spawn(async move {
            match AssertUnwindSafe(future).catch_unwind().await {
                Ok(value) => {
                    let _ = sender.send(value);
                }
                Err(payload) => {
                    let message = panic_message(payload.as_ref());
                    log::error!("greece: async task panicked: {message}");
                }
            }
        });

        // Keep the abort guard inside the future so dropping the returned
        // Task before its first poll still cancels the tokio work.
        let cancel = CancelOnDrop(join.abort_handle());
        async_cx.spawn(async move |cx| {
            let _cancel = cancel;
            // GPUI's deterministic test scheduler does not wait for external
            // wakeups, so drive the receiver to completion on the test thread.
            // Production keeps the callback fully asynchronous.
            let result = if cx.is_test() {
                futures::executor::block_on(receiver)
            } else {
                receiver.await
            };
            let Ok(value) = result else {
                return;
            };
            let _ = cx.update(|app| {
                apply(value, app);
                notify_root(app);
            });
        })
    }

    /// Runs a future silently: its result applies on the main thread without
    /// refreshing the root or repainting all windows.
    pub fn spawn_silent<F, R>(
        &self,
        future: F,
        cx: &mut App,
        apply: impl FnOnce(R, &mut App) + 'static,
    ) -> Task<()>
    where
        F: Future<Output = R> + Send + 'static,
        R: Send + 'static,
    {
        let runtime = self.executor.clone();
        let async_cx = cx.to_async();
        let (sender, receiver) = oneshot::channel::<R>();
        let join = runtime.spawn(async move {
            match AssertUnwindSafe(future).catch_unwind().await {
                Ok(value) => {
                    let _ = sender.send(value);
                }
                Err(payload) => {
                    let message = panic_message(payload.as_ref());
                    log::error!("greece: async task panicked: {message}");
                }
            }
        });
        let cancel = CancelOnDrop(join.abort_handle());
        async_cx.spawn(async move |cx| {
            let _cancel = cancel;
            let result = if cx.is_test() {
                futures::executor::block_on(receiver)
            } else {
                receiver.await
            };
            let Ok(value) = result else {
                return;
            };
            let _ = cx.update(|app| {
                apply(value, app);
            });
        })
    }
}

impl Global for Io {}

struct CancelOnDrop(tokio::task::AbortHandle);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&'static str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".to_owned()
    }
}

fn notify_root(cx: &mut App) {
    if let Some(root) = crate::app::Root::try_global(cx) {
        root.update(cx, |_, cx| cx.notify());
    } else {
        cx.refresh_windows();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, Context, Render, TestAppContext, Window, div};
    use std::time::Duration;

    struct Counter {
        value: usize,
    }

    impl Render for Counter {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut Context<Self>,
        ) -> impl gpui::IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn spawn_applies_result_on_the_main_thread(cx: &mut TestAppContext) {
        let io = Io::new();
        let counter = cx.update(|cx| cx.new(|_| Counter { value: 0 }));
        let observed = std::rc::Rc::new(std::cell::Cell::new(false));

        let task = cx.update(|cx| {
            io.spawn(
                async {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                    41_usize
                },
                cx,
                {
                    let counter = counter.clone();
                    let observed = observed.clone();
                    move |value, cx| {
                        counter.update(cx, |counter, cx| {
                            counter.value = value + 1;
                            cx.notify();
                        });
                        observed.set(true);
                    }
                },
            )
        });

        cx.run_until_parked();
        assert!(observed.get());
        assert_eq!(cx.update(|cx| counter.read(cx).value), 42);
        drop(task);
    }

    #[gpui::test]
    fn dropping_the_task_cancels_the_apply_callback(cx: &mut TestAppContext) {
        let io = Io::new();
        let observed = std::rc::Rc::new(std::cell::Cell::new(false));
        let task = cx.update(|cx| {
            io.spawn(
                async {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    1_usize
                },
                cx,
                {
                    let observed = observed.clone();
                    move |_, _| observed.set(true)
                },
            )
        });
        drop(task);
        cx.run_until_parked();
        assert!(!observed.get());
    }

    #[test]
    fn panic_message_extracts_strings() {
        let text: Box<dyn Any + Send> = Box::new("boom");
        assert_eq!(panic_message(text.as_ref()), "boom");
        let text: Box<dyn Any + Send> = Box::new(String::from("owned"));
        assert_eq!(panic_message(text.as_ref()), "owned");
    }

    #[gpui::test]
    fn panics_are_caught_without_crashing(cx: &mut TestAppContext) {
        let io = Io::new();
        let called = std::rc::Rc::new(std::cell::Cell::new(false));
        let task = cx.update(|cx| {
            io.spawn(
                async {
                    panic!("test panic");
                    #[allow(unreachable_code)]
                    0_usize
                },
                cx,
                {
                    let called = called.clone();
                    move |_, _| called.set(true)
                },
            )
        });
        cx.run_until_parked();
        assert!(!called.get());
        drop(task);
    }

    #[gpui::test]
    fn io_is_available_as_a_global(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Io::new()));
        let task = cx.update(|cx| {
            let io = Io::global(cx);
            io.spawn(async { 7_usize }, cx, |value, _| {
                assert_eq!(value, 7);
            })
        });
        cx.run_until_parked();
        drop(task);
    }
}
