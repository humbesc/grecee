//! A timed `0..=1` value that moves toward an on or off target.
//!
//! Single responsibility: the on/off face of a [`Channel`], the shared clock of [`HoverFade`](super::HoverFade),
//! [`PressScale`](super::PressScale) and [`Presence`](super::Presence).
//! Durations are divided by the pace speed; reduced motion lands at once.

use std::time::Duration;

use super::{Channel, MotionSettings};
use crate::theme::{Ease, Motion};

/// A `0..=1` value with separate rise and fall durations: a clamped
/// [`Channel`] on the decelerating curve, driven by an on/off target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ramp {
    channel: Channel,
}

impl Ramp {
    /// Starts at 0 (`on == false`) or 1 (`on == true`).
    pub(crate) fn new(on: bool, rise: Duration, fall: Duration) -> Self {
        let ms = u32::try_from(rise.as_millis()).unwrap_or(u32::MAX);
        let motion = Motion::Curve {
            ms,
            ease: Ease::OutCubic,
        };
        Self {
            channel: Channel::new(motion, if on { 1.0 } else { 0.0 }, true).with_fall(fall),
        }
    }

    pub(crate) fn set_on(&mut self, on: bool) {
        self.channel.set_target(if on { 1.0 } else { 0.0 });
    }

    pub(crate) fn is_on(&self) -> bool {
        self.channel.target() == 1.0
    }

    pub(crate) fn resting(&self) -> bool {
        self.channel.resting()
    }

    /// Linear progress (tests only; callers use the eased value).
    #[cfg(test)]
    pub(crate) fn linear(&self) -> f32 {
        self.channel.linear()
    }

    /// Progress through the shared decelerating curve.
    pub(crate) fn eased(&self) -> f32 {
        self.channel.value()
    }

    pub(crate) fn advance(&mut self, dt: f32, settings: &MotionSettings) {
        self.channel.advance(dt, settings);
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
