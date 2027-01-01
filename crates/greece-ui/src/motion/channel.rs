//! [`Channel`]: a value that follows a target through one [`Motion`].
//!
//! Single responsibility: the per-value engine. A `Curve` channel is a
//! generalized ramp (chosen [`Ease`], its own rise and fall times). A `Spring`
//! channel is a [`Sprung`]. A `Loop` channel is a phase that repeats. Pace and
//! reduced motion are read in [`Channel::advance`] and nowhere else.
//!
//! Clamp (D16): a channel built with `clamp == true` never leaves the range
//! between its start (where it was at the last retarget) and its target, and
//! its velocity is zeroed at the bound. Use it for every property that may not
//! overshoot (fill, border, text, opacity, scale). Translate and size pass
//! `false`.
//!
//! The motion types ([`Motion`], [`Ease`], ...) belong to the theme.

use std::time::Duration;

use super::{MotionSettings, Sprung, ease_in_out_cubic, ease_out_cubic, ease_out_expo};
use crate::theme::{Ease, LoopShape, LoopSpec, Motion, SpringSpec};

/// Rest tolerance of a spring channel (values are `0..=1` style amounts).
const SPRING_THRESHOLD: f32 = 0.002;
/// Stiffness of [`Motion::Spring`] channels is never below this, so a bad spec cannot stall.
const MIN_STIFFNESS: f32 = 1.0;

/// Eased progress at linear progress `t` (`0..=1`).
fn apply_ease(ease: Ease, t: f32) -> f32 {
    match ease {
        Ease::Linear => t.clamp(0.0, 1.0),
        Ease::OutCubic => ease_out_cubic(t),
        Ease::InOutCubic => ease_in_out_cubic(t),
        Ease::OutExpo => ease_out_expo(t),
        Ease::Bezier(b) => b.ease(t),
    }
}

/// A value that follows a target through a [`Motion`]. Caller-owned state.
///
/// `Curve` channels work on `0..=1` (the ease maps that range; a value outside
/// it moves linearly), which covers opacity, scale and color amounts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Channel {
    motion: Motion,
    clamp: bool,
    /// Value at the last retarget; one end of the clamp range.
    origin: f32,
    target: f32,
    /// Curve: linear progress. Spring: unused.
    lin: f32,
    spring: Sprung,
    /// Loop phase, `0..1`.
    phase: f32,
    /// Curve fall time in seconds when it differs from the rise (see [`Channel::with_fall`]).
    fall: Option<f32>,
}

impl Channel {
    /// A channel resting at `start`. `clamp` is `!prop.may_overshoot()`.
    pub fn new(motion: Motion, start: f32, clamp: bool) -> Self {
        let (stiffness, damping) = match motion {
            Motion::Spring(s) => (s.stiffness.max(MIN_STIFFNESS), s.damping),
            _ => (SpringSpec::SNAPPY.stiffness, SpringSpec::SNAPPY.damping),
        };
        Self {
            motion,
            clamp,
            origin: start,
            target: start,
            lin: start,
            spring: Sprung::with_config(start, start, stiffness, damping, SPRING_THRESHOLD),
            phase: 0.0,
            fall: None,
        }
    }

    /// Curve channels only: a different duration when the value falls.
    pub fn with_fall(mut self, fall: Duration) -> Self {
        self.fall = Some(fall.as_secs_f32());
        self
    }

    /// The motion this channel runs.
    pub fn motion(&self) -> Motion {
        self.motion
    }

    /// Where the channel is heading.
    pub fn target(&self) -> f32 {
        self.target
    }

    /// Sets the target. The clamp range restarts from the current value.
    pub fn set_target(&mut self, t: f32) {
        if t == self.target {
            return;
        }
        self.origin = self.value();
        self.target = t;
        self.spring.set_target(t);
    }

    /// Moves time forward by `dt` seconds. The only place pace and reduced
    /// motion are read.
    pub fn advance(&mut self, dt: f32, settings: &MotionSettings) {
        let reduced = settings.reduce_motion.is_active();
        match self.motion {
            Motion::Off => self.land(),
            Motion::Curve { ms, .. } => self.advance_curve(dt, settings, reduced, ms),
            Motion::Spring(_) => self.advance_spring(dt, settings, reduced),
            Motion::Loop(spec) => self.advance_loop(dt, settings, reduced, spec),
        }
    }

    fn land(&mut self) {
        self.lin = self.target;
        self.spring.value = self.target;
        self.spring.velocity = 0.0;
    }

    fn advance_curve(&mut self, dt: f32, s: &MotionSettings, reduced: bool, ms: u32) {
        let rising = self.target >= self.lin;
        let duration = match self.fall {
            Some(f) if !rising => f,
            _ => ms as f32 / 1000.0,
        };
        if reduced || duration <= 0.0 {
            return self.land();
        }
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let step = dt * s.pace.speed() / duration;
        self.lin = if rising {
            (self.lin + step).min(self.target)
        } else {
            (self.lin - step).max(self.target)
        };
    }

    fn advance_spring(&mut self, dt: f32, s: &MotionSettings, reduced: bool) {
        self.spring.follow_with(dt, s.pace, reduced);
        if !self.clamp {
            return;
        }
        let (lo, hi) = self.range();
        let v = self.spring.value;
        if v < lo || v > hi {
            self.spring.value = v.clamp(lo, hi);
            self.spring.velocity = 0.0;
        }
    }

    fn advance_loop(&mut self, dt: f32, s: &MotionSettings, reduced: bool, spec: LoopSpec) {
        if reduced || spec.period_ms == 0 {
            self.phase = 0.0;
        } else if dt.is_finite() && dt > 0.0 {
            let turns = dt * s.pace.speed() / (spec.period_ms as f32 / 1000.0);
            self.phase = (self.phase + turns).fract();
        }
    }

    fn range(&self) -> (f32, f32) {
        (self.origin.min(self.target), self.origin.max(self.target))
    }

    /// Current value: eased for `Curve`, physical for `Spring`, the loop's
    /// shape for `Loop`; kept between start and target when clamped.
    pub fn value(&self) -> f32 {
        let raw = match self.motion {
            Motion::Off => self.target,
            Motion::Curve { ease, .. } => {
                if (0.0..=1.0).contains(&self.lin) {
                    apply_ease(ease, self.lin)
                } else {
                    self.lin
                }
            }
            Motion::Spring(_) => self.spring.value,
            Motion::Loop(spec) => match spec.shape {
                LoopShape::Pulse => 0.5 - 0.5 * (self.phase * std::f32::consts::TAU).cos(),
                LoopShape::Spin => self.phase,
            },
        };
        if self.clamp && !matches!(self.motion, Motion::Loop(_)) {
            let (lo, hi) = self.range();
            raw.clamp(lo, hi)
        } else {
            raw
        }
    }

    /// True when the value has reached its target. A `Loop` never rests.
    pub fn resting(&self) -> bool {
        match self.motion {
            Motion::Off => true,
            Motion::Curve { .. } => self.lin == self.target,
            Motion::Spring(_) => self.spring.resting(),
            Motion::Loop(_) => false,
        }
    }

    /// Linear progress of a `Curve` channel (tests only).
    #[cfg(test)]
    pub(crate) fn linear(&self) -> f32 {
        self.lin
    }

    /// For a `Loop`, the redraw limit in milliseconds (never every frame).
    pub fn redraw_ms(&self) -> Option<u32> {
        match self.motion {
            Motion::Loop(spec) => Some(spec.redraw_ms),
            _ => None,
        }
    }
}
