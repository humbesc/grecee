//! A timed `0..=1` value that moves toward an on or off target.
//!
//! Single responsibility: the shared clock of [`HoverFade`](super::HoverFade),
//! [`PressScale`](super::PressScale) and [`Presence`](super::Presence).
//! Durations are divided by the pace speed; reduced motion lands at once.

use std::time::Duration;

use super::{MotionSettings, ease_out_cubic};

/// A linear `0..=1` value with separate rise and fall durations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ramp {
    value: f32,
    on: bool,
    rise: f32,
    fall: f32,
}

impl Ramp {
    /// Starts at 0 (`on == false`) or 1 (`on == true`).
    pub(crate) fn new(on: bool, rise: Duration, fall: Duration) -> Self {
        Self {
            value: if on { 1.0 } else { 0.0 },
            on,
            rise: rise.as_secs_f32(),
            fall: fall.as_secs_f32(),
        }
    }

    pub(crate) fn set_on(&mut self, on: bool) {
        self.on = on;
    }

    pub(crate) fn is_on(&self) -> bool {
        self.on
    }

    pub(crate) fn resting(&self) -> bool {
        self.value == if self.on { 1.0 } else { 0.0 }
    }

    /// Linear progress (tests only; callers use the eased value).
    #[cfg(test)]
    pub(crate) fn linear(&self) -> f32 {
        self.value
    }

    /// Progress through the shared decelerating curve.
    pub(crate) fn eased(&self) -> f32 {
        ease_out_cubic(self.value)
    }

    pub(crate) fn advance(&mut self, dt: f32, settings: &MotionSettings) {
        let target = if self.on { 1.0 } else { 0.0 };
        let duration = if self.on { self.rise } else { self.fall };
        if settings.reduce_motion.is_active() || duration <= 0.0 {
            self.value = target;
            return;
        }
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let step = dt * settings.pace.speed() / duration;
        self.value = if self.on {
            (self.value + step).min(1.0)
        } else {
            (self.value - step).max(0.0)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{MotionPace, ReduceMotion};

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn rises_and_falls_at_their_own_durations() {
        let s = MotionSettings::default();
        let mut r = Ramp::new(false, SECOND, SECOND / 2);
        r.set_on(true);
        r.advance(0.5, &s);
        assert!((r.linear() - 0.5).abs() < 1e-6);
        r.advance(5.0, &s);
        assert!(r.resting());
        r.set_on(false);
        r.advance(0.25, &s);
        assert!((r.linear() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn pace_scales_time_and_reduced_motion_lands_at_once() {
        let fast = MotionSettings::new(MotionPace::Fast, false);
        let mut r = Ramp::new(false, SECOND, SECOND);
        r.set_on(true);
        r.advance(0.25, &fast);
        assert!((r.linear() - 0.5).abs() < 1e-6);
        let reduced = MotionSettings::new(MotionPace::Default, ReduceMotion::Reduce);
        r.set_on(false);
        r.advance(0.0, &reduced);
        assert!(r.resting() && r.linear() == 0.0);
    }
}
