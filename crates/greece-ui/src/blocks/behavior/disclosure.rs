//! Behavior block `disclosure`: open state with generation and focus return (design D9).
//!
//! `open` is controlled when the caller sets it, else keyed (`default_open`).
//! `on_change` fires in both modes. The mode is fixed on the first frame.

use std::rc::Rc;
use std::time::Duration;

use gpui::{App, ElementId, Entity, FocusHandle, Window};

use super::delay::Delay;
use crate::blocks::state::{Scope, Slot};

/// Called with the new open value.
pub type OpenChange = Rc<dyn Fn(bool, &mut App)>;

/// Configuration of one disclosure. Built by the component, resolved in render.
#[derive(Clone, Default)]
pub struct Disclosure {
    /// `Some` means controlled by the caller.
    pub open: Option<bool>,
    pub default_open: bool,
    /// Wait before an open or close request applies; zero applies at once.
    pub open_delay: Duration,
    pub close_delay: Duration,
    pub return_focus: bool,
    pub on_change: Option<OpenChange>,
}

/// The keyed state behind a disclosure.
pub struct DisclosureState {
    pub open: bool,
    /// Counts openings. Key hosted state with `Scope::fresh(generation)`.
    pub generation: u32,
    /// Whether the first frame was controlled; a flip is a bug.
    controlled: bool,
    return_to: Option<FocusHandle>,
    /// A newer request voids a pending delayed one.
    delay: Delay,
}

impl DisclosureState {
    fn new(open: bool, controlled: bool) -> Self {
        Self { open, generation: u32::from(open), controlled, return_to: None, delay: Delay::default() }
    }

    /// Sets `open`; returns whether it changed. A closed to open change bumps the generation.
    fn set(&mut self, open: bool) -> bool {
        if self.open == open {
            return false;
        }
        self.open = open;
        if open {
            self.generation += 1;
        }
        true
    }
}

impl Disclosure {
    /// Reads the controlled value if set, else the keyed default. Call in render only.
    pub fn resolve(&self, id: &ElementId, window: &mut Window, cx: &mut App) -> DisclosureHandle {
        let controlled = self.open.is_some();
        let initial = self.open.unwrap_or(self.default_open);
        let state = Scope::new(id).slot(Slot::Disclosure, window, cx, |_, _| {
            DisclosureState::new(initial, controlled)
        });
        state.update(cx, |s, _| {
            debug_assert_eq!(
                s.controlled, controlled,
                "disclosure {id:?} switched between controlled and keyed"
            );
            if let Some(open) = self.open {
                s.set(open);
            }
        });
        DisclosureHandle {
            state,
            controlled,
            return_focus: self.return_focus,
            on_change: self.on_change.clone(),
            open_delay: self.open_delay,
            close_delay: self.close_delay,
        }
    }
}

/// A cloneable handle, safe to call from a handler.
#[derive(Clone)]
pub struct DisclosureHandle {
    state: Entity<DisclosureState>,
    controlled: bool,
    return_focus: bool,
    on_change: Option<OpenChange>,
    open_delay: Duration,
    close_delay: Duration,
}

impl DisclosureHandle {
    pub fn is_open(&self, cx: &App) -> bool {
        self.state.read(cx).open
    }

    pub fn generation(&self, cx: &App) -> u32 {
        self.state.read(cx).generation
    }

    pub fn open(&self, cx: &mut App) {
        self.request(true, cx);
    }

    pub fn close(&self, cx: &mut App) {
        self.request(false, cx);
    }

    pub fn toggle(&self, cx: &mut App) {
        let next = !self.is_open(cx);
        self.request(next, cx);
    }

    /// Remembers the focused element so `return_focus` can restore it. Call when opening.
    pub fn remember_focus(&self, window: &Window, cx: &mut App) {
        if self.return_focus {
            let focused = window.focused(cx);
            self.state.update(cx, |s, _| s.return_to = focused);
        }
    }

    /// Gives focus back to what `remember_focus` saved. Call when closing.
    pub fn restore_focus(&self, window: &mut Window, cx: &mut App) {
        if let Some(handle) = self.state.update(cx, |s, _| s.return_to.take()) {
            window.focus(&handle, cx);
        }
    }

    /// Applies after the open or close delay. A newer request voids a pending one.
    fn request(&self, open: bool, cx: &mut App) {
        let wait = if open { self.open_delay } else { self.close_delay };
        let delay = self.state.read(cx).delay.clone();
        if wait.is_zero() {
            delay.cancel();
            self.apply(open, cx);
        } else {
            let this = self.clone();
            delay.start(wait, cx, move |cx| this.apply(open, cx));
        }
    }

    /// Controlled: only reports the request, the caller owns the value.
    /// Keyed: applies it, refreshes the owner view, then reports.
    fn apply(&self, open: bool, cx: &mut App) {
        let changed = if self.controlled {
            self.state.read(cx).open != open
        } else {
            self.state.update(cx, |s, cx| {
                let changed = s.set(open);
                if changed {
                    cx.notify();
                }
                changed
            })
        };
        if changed && let Some(f) = &self.on_change {
            f(open, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{AppContext as _, TestAppContext};

    use super::*;

    fn handle(cx: &mut TestAppContext, d: &Disclosure) -> DisclosureHandle {
        cx.update(|cx| {
            let controlled = d.open.is_some();
            let initial = d.open.unwrap_or(d.default_open);
            let state = cx.new(|_| DisclosureState::new(initial, controlled));
            DisclosureHandle {
                state,
                controlled,
                return_focus: d.return_focus,
                on_change: d.on_change.clone(),
                open_delay: d.open_delay,
                close_delay: d.close_delay,
            }
        })
    }

    fn recorder() -> (OpenChange, Rc<RefCell<Vec<bool>>>) {
        let log = Rc::new(RefCell::new(Vec::new()));
        let sink = log.clone();
        (Rc::new(move |v, _| sink.borrow_mut().push(v)), log)
    }

    #[test]
    fn generation_counts_openings() {
        let mut cx = TestAppContext::single();
        let h = handle(&mut cx, &Disclosure::default());
        cx.update(|cx| {
            assert_eq!(h.generation(cx), 0);
            h.open(cx);
            h.open(cx); // already open: no bump
            assert_eq!(h.generation(cx), 1);
            h.close(cx);
            assert_eq!(h.generation(cx), 1);
            h.toggle(cx);
            assert_eq!((h.is_open(cx), h.generation(cx)), (true, 2));
        });
    }

    #[test]
    fn default_open_starts_open_in_generation_one() {
        let mut cx = TestAppContext::single();
        let d = Disclosure { default_open: true, ..Default::default() };
        let h = handle(&mut cx, &d);
        cx.update(|cx| assert_eq!((h.is_open(cx), h.generation(cx)), (true, 1)));
    }

    #[test]
    fn keyed_mode_applies_and_reports() {
        let mut cx = TestAppContext::single();
        let (f, log) = recorder();
        let h = handle(&mut cx, &Disclosure { on_change: Some(f), ..Default::default() });
        cx.update(|cx| {
            h.toggle(cx);
            assert!(h.is_open(cx));
            h.close(cx);
            assert!(!h.is_open(cx));
        });
        assert_eq!(*log.borrow(), [true, false]);
    }

    #[test]
    fn controlled_mode_only_reports() {
        let mut cx = TestAppContext::single();
        let (f, log) = recorder();
        let d = Disclosure { open: Some(false), on_change: Some(f), ..Default::default() };
        let h = handle(&mut cx, &d);
        cx.update(|cx| {
            h.open(cx);
            assert!(!h.is_open(cx), "the caller owns the value");
            h.close(cx); // already closed: nothing to report
        });
        assert_eq!(*log.borrow(), [true]);
    }

    #[test]
    fn controlled_value_change_bumps_generation() {
        let mut cx = TestAppContext::single();
        let h = handle(&mut cx, &Disclosure { open: Some(false), ..Default::default() });
        cx.update(|cx| {
            h.state.update(cx, |s, _| s.set(true));
            assert_eq!(h.generation(cx), 1);
        });
    }
}
