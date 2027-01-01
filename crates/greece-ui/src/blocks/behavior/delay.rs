//! Behavior block `delay`: a one-shot timer that a later `start` or `cancel` voids.
//!
//! Each `start` bumps a generation. When the wait ends, `run` fires only if the
//! generation is still the one `start` saw. Clones share the generation.
//! Tooltip and submenu waits still come from `metrics.motion`.
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::App;

#[derive(Clone, Default)]
pub struct Delay {
    generation: Rc<Cell<u32>>,
}

impl Delay {
    /// Bumps the generation, waits `after`, runs only if no later `start` or `cancel` happened.
    pub fn start(&self, after: Duration, cx: &mut App, run: impl FnOnce(&mut App) + 'static) {
        self.start_with(after, run, |wait, fire| {
            cx.spawn(async move |cx| {
                cx.background_executor().timer(wait).await;
                cx.update(|cx| fire(cx));
            })
            .detach();
        });
    }

    /// Voids the pending run, if any.
    pub fn cancel(&self) {
        self.bump();
    }

    /// `start` with the timer injected: `spawner` must call `fire` once after `wait`.
    /// The context type `C` is free so tests need no window and no clock.
    pub fn start_with<C: 'static>(
        &self,
        after: Duration,
        run: impl FnOnce(&mut C) + 'static,
        spawner: impl FnOnce(Duration, Box<dyn FnOnce(&mut C)>),
    ) {
        let ticket = self.bump();
        let generation = self.generation.clone();
        spawner(
            after,
            Box::new(move |cx| {
                if generation.get() == ticket {
                    run(cx);
                }
            }),
        );
    }

    fn bump(&self) -> u32 {
        let next = self.generation.get().wrapping_add(1);
        self.generation.set(next);
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Fire = Box<dyn FnOnce(&mut Vec<&'static str>)>;

    /// Stores the fire callbacks so a test decides when each wait "ends".
    fn arm(d: &Delay, slot: &Rc<std::cell::RefCell<Vec<Fire>>>, tag: &'static str) {
        let slot = slot.clone();
        d.start_with(
            Duration::from_millis(1),
            move |log: &mut Vec<&'static str>| log.push(tag),
            move |_, fire| slot.borrow_mut().push(fire),
        );
    }

    fn run_all(slot: &Rc<std::cell::RefCell<Vec<Fire>>>) -> Vec<&'static str> {
        let mut log = Vec::new();
        for fire in slot.borrow_mut().drain(..) {
            fire(&mut log);
        }
        log
    }

    #[test]
    fn single_start_runs() {
        let (d, slot) = (Delay::default(), Rc::default());
        arm(&d, &slot, "a");
        assert_eq!(run_all(&slot), ["a"]);
    }

    #[test]
    fn later_start_voids_earlier() {
        let (d, slot) = (Delay::default(), Rc::default());
        arm(&d, &slot, "a");
        arm(&d, &slot, "b");
        assert_eq!(run_all(&slot), ["b"]);
    }

    #[test]
    fn cancel_voids_pending() {
        let (d, slot) = (Delay::default(), Rc::default());
        arm(&d, &slot, "a");
        d.cancel();
        assert!(run_all(&slot).is_empty());
    }

    #[test]
    fn clone_shares_generation() {
        let (d, slot) = (Delay::default(), Rc::default());
        arm(&d, &slot, "a");
        d.clone().cancel();
        arm(&d, &slot, "b");
        assert_eq!(run_all(&slot), ["b"]);
    }
}
