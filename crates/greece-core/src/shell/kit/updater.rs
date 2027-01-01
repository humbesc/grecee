//! A handle that lets a module reach its own state from an event callback.

use gpui::{App, WeakEntity};
use std::rc::Rc;

use super::host::{ShellHost, ShellLayout};
use super::modules::Modules;

trait Access {
    fn with(&self, cx: &mut App, f: &mut dyn FnMut(&mut Modules) -> bool);
}

struct HostAccess<L: ShellLayout>(WeakEntity<ShellHost<L>>);

impl<L: ShellLayout> Access for HostAccess<L> {
    fn with(&self, cx: &mut App, f: &mut dyn FnMut(&mut Modules) -> bool) {
        let _ = self.0.update(cx, |host, cx| {
            if f(host.modules_mut()) {
                cx.notify();
            }
        });
    }
}

/// Cloneable handle to the shell's modules.
///
/// Event callbacks (drag, hover, click) hold one. [`Updater::update`] runs a
/// closure on the modules and repaints when the closure returns `true`.
#[derive(Clone)]
pub struct Updater(Option<Rc<dyn Access>>);

impl Updater {
    /// A handle that reaches nothing. Used by module tests.
    pub fn detached() -> Self {
        Self(None)
    }

    pub(super) fn for_host<L: ShellLayout>(weak: WeakEntity<ShellHost<L>>) -> Self {
        Self(Some(Rc::new(HostAccess(weak))))
    }

    /// Runs `f` on the modules. `f` returns its result and whether to repaint.
    /// Returns `None` when the shell is gone or the handle is detached.
    pub fn update<R>(&self, cx: &mut App, f: impl FnOnce(&mut Modules) -> (R, bool)) -> Option<R> {
        let access = self.0.as_ref()?;
        let mut f = Some(f);
        let mut out = None;
        access.with(cx, &mut |modules| {
            let Some(f) = f.take() else { return false };
            let (result, notify) = f(modules);
            out = Some(result);
            notify
        });
        out
    }
}
