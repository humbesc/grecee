//! Toast notifications.
//!
//! [`ToastStack`] owns the active toasts and their expiry timers. Screens and
//! stores push notifications through the [`ToastHandle`] global, which only
//! holds a weak reference to the stack, so they never need to keep a direct
//! entity handle.

use gpui::{
    App, AppContext, Context, ElementId, Entity, Global, IntoElement, ParentElement, Render,
    SharedString, Styled, Task, WeakEntity, Window, div,
};
use greece_ui::{Msg, ToastCard};
use std::time::Duration;

/// Default time a toast remains visible.
pub const DEFAULT_TOAST_DURATION: Duration = Duration::from_secs(4);

/// A toast value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    /// Message shown in the toast.
    pub message: SharedString,
    /// How long the toast stays visible.
    pub duration: Duration,
}

impl Toast {
    /// Creates a toast with [`DEFAULT_TOAST_DURATION`].
    pub fn new(message: impl Into<SharedString>) -> Self {
        Self {
            message: message.into(),
            duration: DEFAULT_TOAST_DURATION,
        }
    }

    /// Sets how long the toast stays visible.
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Alias for [`Toast::with_duration`].
    #[deprecated(note = "use `with_duration`")]
    pub fn duration(self, duration: Duration) -> Self {
        self.with_duration(duration)
    }
}

struct ActiveToast {
    id: u64,
    toast: Toast,
    _timer: Task<()>,
}

/// Entity holding the active toasts and their timers.
pub struct ToastStack {
    toasts: Vec<ActiveToast>,
    next_id: u64,
}

impl Default for ToastStack {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastStack {
    /// Creates an empty toast stack.
    pub fn new() -> Self {
        Self {
            toasts: Vec::new(),
            next_id: 0,
        }
    }

    /// Appends a toast and starts its expiry timer.
    pub fn push(&mut self, toast: Toast, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);

        let duration = toast.duration;
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(duration).await;
            this.update(cx, |stack, cx| {
                let previous_len = stack.toasts.len();
                stack.toasts.retain(|entry| entry.id != id);
                if stack.toasts.len() != previous_len {
                    cx.notify();
                }
            })
            .ok();
        });

        self.toasts.push(ActiveToast {
            id,
            toast,
            _timer: timer,
        });
        cx.notify();
    }

    /// Number of active toasts.
    pub fn len(&self) -> usize {
        self.toasts.len()
    }

    /// True when no toast is active.
    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }

    /// Active toast values in insertion order.
    pub fn toasts(&self) -> impl Iterator<Item = &Toast> {
        self.toasts.iter().map(|entry| &entry.toast)
    }

    /// Alias for [`ToastStack::toasts`].
    #[deprecated(note = "use `toasts`")]
    pub fn active(&self) -> impl Iterator<Item = &Toast> {
        self.toasts()
    }

    /// Removes all active toasts.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if !self.toasts.is_empty() {
            self.toasts.clear();
            cx.notify();
        }
    }
}

impl Render for ToastStack {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = self.toasts.iter().map(|entry| {
            let id = entry.id;
            ToastCard::new(
                ElementId::NamedInteger("greece-toast".into(), id),
                Msg::literal(entry.toast.message.clone()),
            )
            .on_dismiss(cx.listener(move |stack, _, _, cx| {
                stack.toasts.retain(|entry| entry.id != id);
                cx.notify();
            }))
        });
        div().flex().flex_col().items_end().gap_2().children(cards)
    }
}

/// Global weak handle used to push toasts without holding the stack entity.
#[derive(Clone)]
pub struct ToastHandle(WeakEntity<ToastStack>);

impl ToastHandle {
    /// Wraps a toast stack entity.
    pub fn new(stack: &Entity<ToastStack>) -> Self {
        Self(stack.downgrade())
    }

    /// Returns the registered toast handle.
    pub fn global(cx: &App) -> Self {
        cx.global::<Self>().clone()
    }

    /// Appends a toast to the stack if it is still alive.
    pub fn push(&self, toast: Toast, cx: &mut App) {
        if let Some(stack) = self.0.upgrade() {
            stack.update(cx, |stack, cx| stack.push(toast, cx));
        }
    }

    /// True when the toast stack entity is still alive.
    pub fn is_alive(&self) -> bool {
        self.0.is_upgradable()
    }
}

impl Global for ToastHandle {}

/// Creates a toast stack and installs its [`ToastHandle`] global.
pub fn init_toasts(cx: &mut App) -> Entity<ToastStack> {
    if let Some(handle) = cx.try_global::<ToastHandle>() {
        if let Some(stack) = handle.0.upgrade() {
            return stack;
        }
    }
    let stack = cx.new(|_| ToastStack::new());
    cx.set_global(ToastHandle::new(&stack));
    stack
}

/// Convenience helper for the bottom offset used by the root render pass.
pub fn toast_bottom_offset(footing: crate::shell::Footing) -> gpui::Pixels {
    footing.height + footing.safe_inset
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, TestBackgroundExecutorExt as _};

    #[gpui::test]
    fn push_appends_without_a_direct_entity_handle(cx: &mut TestAppContext) {
        let stack = cx.update(|cx| init_toasts(cx));
        let handle = cx.update(|cx| ToastHandle::global(cx));

        cx.update(|cx| {
            handle.push(Toast::new("Saved"), cx);
        });

        cx.update(|cx| {
            let stack = stack.read(cx);
            assert_eq!(stack.len(), 1);
            assert_eq!(
                stack.toasts().next().map(|toast| toast.message.as_ref()),
                Some("Saved")
            );
        });
    }

    #[gpui::test]
    fn context_extension_pushes_toasts(cx: &mut TestAppContext) {
        use crate::GpuiContextExt;

        let stack = cx.update(|cx| init_toasts(cx));
        cx.update(|cx| {
            cx.toasts().push(Toast::new("From extension"), cx);
        });

        cx.update(|cx| {
            assert_eq!(stack.read(cx).len(), 1);
        });
    }

    #[gpui::test]
    fn expired_toasts_are_removed(cx: &mut TestAppContext) {
        let mut visual = cx.add_empty_window();
        let stack = visual.update(|_, cx| init_toasts(cx));
        let handle = visual.update(|_, cx| ToastHandle::global(cx));

        visual.update(|_, cx| {
            handle.push(
                Toast::new("Brief").with_duration(Duration::from_millis(10)),
                cx,
            );
        });
        assert_eq!(visual.update(|_, cx| stack.read(cx).len()), 1);

        visual
            .background_executor()
            .advance_clock(Duration::from_millis(20));
        visual.run_until_parked();
        assert_eq!(visual.update(|_, cx| stack.read(cx).len()), 0);
    }
}
