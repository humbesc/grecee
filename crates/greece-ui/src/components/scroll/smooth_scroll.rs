//! Animated scroll offset changes.
//!
//! Responsibility: move a [`ScrollHandle`] toward a target offset over
//! several frames instead of snapping. It is a cheap-to-clone handle, not an
//! element: create it once, give it to [`ScrollArea::smooth`], and call
//! [`SmoothScroll::scroll_to`], [`scroll_by`](SmoothScroll::scroll_by) or
//! [`page`](SmoothScroll::page) from anywhere. The area drives
//! [`SmoothScroll::tick`] each frame. Reduced motion lands on the target at
//! once. A wheel or drag that moves the handle mid-flight cancels the glide.
//!
//! ```ignore
//! let smooth = SmoothScroll::new(&handle);
//! smooth.scroll_to(px(0.0), px(400.0)); // x, y distance from the start
//! ```
//!
//! [`ScrollArea::smooth`]: crate::ScrollArea::smooth

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{App, Pixels, ScrollHandle, Window, point, px};

use super::thumb::PAGE_SHARE;
use crate::motion::{MotionContextExt as _, Sprung};

/// Longest frame step fed to the spring, so a stalled frame does not jump.
/// Non-scaling safety bound.
const MAX_STEP_SECS: f32 = 0.05;
/// Step used on the first frame of a glide, when there is no earlier frame
/// to measure from: one frame at 60 Hz. Non-scaling.
const FIRST_STEP_SECS: f32 = 1.0 / 60.0;
/// A handle that moved this far from the glide's own position was moved by
/// someone else. Non-scaling tolerance in logical pixels.
const EXTERNAL_MOVE: f32 = 1.5;

struct State {
    x: Sprung,
    y: Sprung,
    active: bool,
    last_tick: Option<Instant>,
}

/// Drives a [`ScrollHandle`] toward a target with a spring.
#[derive(Clone)]
pub struct SmoothScroll {
    handle: ScrollHandle,
    state: Rc<RefCell<State>>,
}

impl SmoothScroll {
    /// Creates a glide over `handle`.
    pub fn new(handle: &ScrollHandle) -> Self {
        // Springs has no position preset (only unit-range value springs), so the glide keeps the default Sprung.
        Self {
            handle: handle.clone(),
            state: Rc::new(RefCell::new(State {
                x: Sprung::new(0.0, 0.0),
                y: Sprung::new(0.0, 0.0),
                active: false,
                last_tick: None,
            })),
        }
    }

    /// True while a glide is running.
    pub fn is_animating(&self) -> bool {
        self.state.borrow().active
    }

    /// Glides to `x` and `y`, measured as the distance from the start.
    pub fn scroll_to(&self, x: impl Into<Pixels>, y: impl Into<Pixels>) {
        let max = self.handle.max_offset();
        let (x, y) = (x.into().as_f32(), y.into().as_f32());
        let mut state = self.state.borrow_mut();
        if !state.active {
            let offset = self.handle.offset();
            state.x = Sprung::new(-offset.x.as_f32(), 0.0);
            state.y = Sprung::new(-offset.y.as_f32(), 0.0);
            state.last_tick = None;
        }
        state.x.set_target(x.clamp(0.0, max.x.as_f32().max(0.0)));
        state.y.set_target(y.clamp(0.0, max.y.as_f32().max(0.0)));
        state.active = true;
    }

    /// Glides by `dx` and `dy` from the current target.
    pub fn scroll_by(&self, dx: impl Into<Pixels>, dy: impl Into<Pixels>) {
        let (tx, ty) = {
            let state = self.state.borrow();
            if state.active {
                (state.x.target, state.y.target)
            } else {
                let offset = self.handle.offset();
                (-offset.x.as_f32(), -offset.y.as_f32())
            }
        };
        self.scroll_to(tx + dx.into().as_f32(), ty + dy.into().as_f32());
    }

    /// Glides one viewport page. `direction` is `-1` for back, `1` for forward.
    pub fn page(&self, direction: i8) {
        let height = self.handle.bounds().size.height;
        self.scroll_by(px(0.0), height * (PAGE_SHARE * f32::from(direction)));
    }

    /// Advances the glide by one frame. Call once per render.
    pub fn tick(&self, window: &mut Window, cx: &App) {
        // gpui's clock: the virtual one in tests, so `advance_clock` moves the glide.
        let now = cx.background_executor().now();
        let settings = cx.motion_settings();
        let mut state = self.state.borrow_mut();
        if !state.active {
            return;
        }
        let offset = self.handle.offset();
        let moved_elsewhere = (-offset.y.as_f32() - state.y.value).abs() > EXTERNAL_MOVE
            || (-offset.x.as_f32() - state.x.value).abs() > EXTERNAL_MOVE;
        if moved_elsewhere && state.last_tick.is_some() {
            state.active = false;
            return;
        }
        let dt = state
            .last_tick
            .map_or(FIRST_STEP_SECS, |last| (now - last).as_secs_f32())
            .min(MAX_STEP_SECS);
        state.last_tick = Some(now);
        state
            .x
            .follow_with(dt, settings.pace, settings.reduce_motion);
        state
            .y
            .follow_with(dt, settings.pace, settings.reduce_motion);
        self.handle
            .set_offset(point(px(-state.x.value), px(-state.y.value)));
        if state.x.resting() && state.y.resting() {
            state.active = false;
        } else {
            window.request_animation_frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_idle_glide_is_not_animating() {
        let smooth = SmoothScroll::new(&ScrollHandle::new());
        assert!(!smooth.is_animating());
    }

    #[test]
    fn a_glide_starts_on_scroll_to() {
        let smooth = SmoothScroll::new(&ScrollHandle::new());
        smooth.scroll_to(px(0.0), px(10.0));
        assert!(smooth.is_animating());
    }
}
