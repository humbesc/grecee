//! [`Springs`]: presets for small values that settle, such as a scrollbar
//! fade or a slider value bubble.
//!
//! Single responsibility: named [`Sprung`] tunings and a value that follows a
//! target through one of them.

use gpui::Window;

use super::{MotionSettings, Sprung, request_frame_if_needed};

/// Stiffness of [`Springs::snappy`]. Quick, barely overshoots.
const SNAPPY_STIFFNESS: f32 = 400.0;
/// Damping of [`Springs::snappy`].
const SNAPPY_DAMPING: f32 = 34.0;
/// Stiffness of [`Springs::gentle`]. Slow, soft landing.
const GENTLE_STIFFNESS: f32 = 120.0;
/// Damping of [`Springs::gentle`]. Critically damped: no overshoot.
const GENTLE_DAMPING: f32 = 21.9;
/// Rest tolerance for values in `0..=1` such as opacity.
const UNIT_THRESHOLD: f32 = 0.002;

/// Spring presets. Each returns a [`Settling`] value.
#[derive(Clone, Copy, Debug)]
pub struct Springs;

impl Springs {
    /// A quick spring for small UI values (slider bubble, thumb size).
    pub fn snappy(value: f32) -> Settling {
        Settling::with(value, SNAPPY_STIFFNESS, SNAPPY_DAMPING)
    }

    /// A soft spring with no overshoot (scrollbar fade, opacity).
    pub fn gentle(value: f32) -> Settling {
        Settling::with(value, GENTLE_STIFFNESS, GENTLE_DAMPING)
    }
}

/// A value that follows its target through a spring. Caller-owned state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settling {
    spring: Sprung,
}

impl Settling {
    fn with(value: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            spring: Sprung::with_config(value, value, stiffness, damping, UNIT_THRESHOLD),
        }
    }

    /// Sets where the value should settle.
    pub fn set_target(&mut self, target: f32) {
        self.spring.set_target(target);
    }

    /// The current value.
    pub fn value(&self) -> f32 {
        self.spring.value
    }

    /// Moves time forward by `dt` seconds. Reduced motion lands at once.
    pub fn advance(&mut self, dt: f32, settings: &MotionSettings) {
        self.spring
            .follow_with(dt, settings.pace, settings.reduce_motion);
    }

    /// True when the value has settled.
    pub fn resting(&self) -> bool {
        self.spring.resting()
    }

    /// Requests another frame while the value is moving.
    pub fn request_frame(&self, window: &Window) {
        request_frame_if_needed(window, !self.resting());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(mut v: Settling, s: &MotionSettings) -> (f32, usize) {
        v.set_target(1.0);
        let mut peak = 0.0f32;
        let mut frames = 0;
        while !v.resting() && frames < 2000 {
            v.advance(1.0 / 60.0, s);
            peak = peak.max(v.value());
            frames += 1;
        }
        (peak, frames)
    }

    #[test]
    fn presets_settle_and_snappy_is_faster_than_gentle() {
        let s = MotionSettings::default();
        let (_, snappy) = settle(Springs::snappy(0.0), &s);
        let (peak, gentle) = settle(Springs::gentle(0.0), &s);
        assert!(snappy < gentle && gentle < 2000);
        assert!(peak <= 1.0 + 1e-3, "gentle must not overshoot");
    }
}
