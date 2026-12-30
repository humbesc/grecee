//! Damped spring primitive and its tuning constants.

use gpui::Window;

use super::{MotionPace, ReduceMotion, request_frame_if_needed};

/// Default spring stiffness.
pub const DEFAULT_STIFFNESS: f32 = 170.0;
/// Default spring damping.
pub const DEFAULT_DAMPING: f32 = 26.0;
/// Default rest threshold in logical pixels.
pub const DEFAULT_THRESHOLD: f32 = 0.01;
/// A damped spring driving a scalar value toward a target.
///
/// The six fields are intentionally public so callers can tune an existing
/// spring in place. Use [`Sprung::new`] for a critically damped default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprung {
    /// Current animated value.
    pub value: f32,
    /// Current velocity in units per second.
    pub velocity: f32,
    /// Value the spring is moving toward.
    pub target: f32,
    /// Spring stiffness. Larger values move faster and oscillate quicker.
    pub stiffness: f32,
    /// Spring damping. Larger values remove energy faster.
    pub damping: f32,
    /// Position tolerance used by [`Sprung::resting`].
    pub threshold: f32,
}

impl Sprung {
    /// Creates a spring at `value` with zero velocity.
    pub fn new(value: f32, target: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target,
            stiffness: DEFAULT_STIFFNESS,
            damping: DEFAULT_DAMPING,
            threshold: DEFAULT_THRESHOLD,
        }
    }

    /// Creates a spring with an explicit configuration.
    pub fn with_config(
        value: f32,
        target: f32,
        stiffness: f32,
        damping: f32,
        threshold: f32,
    ) -> Self {
        Self {
            value,
            velocity: 0.0,
            target,
            stiffness,
            damping,
            threshold,
        }
    }

    /// Sets the spring's target.
    pub fn with_target(mut self, target: f32) -> Self {
        self.target = target;
        self
    }

    /// Sets the spring's stiffness.
    pub fn with_stiffness(mut self, stiffness: f32) -> Self {
        self.stiffness = stiffness;
        self
    }

    /// Sets the spring's damping.
    pub fn with_damping(mut self, damping: f32) -> Self {
        self.damping = damping;
        self
    }

    /// Sets the position threshold used to decide when the spring is resting.
    pub fn with_threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold;
        self
    }

    /// Changes the target without restarting the spring.
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Immediately lands on the target with zero velocity.
    pub fn snap_to_target(&mut self) {
        self.value = self.target;
        self.velocity = 0.0;
    }

    /// Returns true when the value is close to the target and nearly still.
    ///
    /// The velocity tolerance is scaled by the spring's natural frequency so
    /// it represents the same amount of settling energy regardless of the
    /// configured stiffness.
    pub fn resting(&self) -> bool {
        self.position_resting() && self.velocity.abs() <= self.velocity_threshold()
    }

    /// Advances the spring by `dt` seconds at the default pace.
    pub fn follow(&mut self, dt: f32) -> &mut Self {
        self.follow_with(dt, MotionPace::Default, ReduceMotion::NoPreference)
    }

    /// Advances the spring with a pace and an optional reduced-motion mode.
    ///
    /// `reduce_motion` accepts either a [`ReduceMotion`] value or a `bool`.
    /// Reduced motion snaps to the target on the first call.
    pub fn follow_with(
        &mut self,
        dt: f32,
        pace: MotionPace,
        reduce_motion: impl Into<ReduceMotion>,
    ) -> &mut Self {
        if reduce_motion.into().is_active() {
            self.snap_to_target();
            return self;
        }

        let (stiffness, damping) = pace.scale(self.stiffness, self.damping);
        self.advance(dt, stiffness, damping, pace.speed());
        self
    }

    /// Advances the spring and requests another frame while it is moving.
    pub fn follow_in(
        &mut self,
        window: &Window,
        dt: f32,
        pace: MotionPace,
        reduce_motion: impl Into<ReduceMotion>,
    ) -> &mut Self {
        self.follow_with(dt, pace, reduce_motion);
        self.request_frame(window);
        self
    }

    /// Requests an animation frame when the spring is not resting.
    pub fn request_frame(&self, window: &Window) {
        request_frame_if_needed(window, !self.resting());
    }

    fn position_resting(&self) -> bool {
        (self.value - self.target).abs() <= self.threshold.abs()
    }

    fn velocity_threshold(&self) -> f32 {
        self.threshold.abs() * self.stiffness.max(0.0).sqrt()
    }

    fn advance(&mut self, dt: f32, stiffness: f32, damping: f32, speed: f32) {
        if !dt.is_finite() || dt <= 0.0 || speed <= 0.0 {
            return;
        }

        // Positive stiffness and damping describe a stable damped harmonic
        // oscillator. Integrating that equation analytically avoids the
        // instability an explicit Euler step can hit at high stiffness.
        if stiffness > 0.0 && damping.is_finite() && self.value.is_finite() {
            // Store velocity in a pace-normalized time base. This makes a
            // paced trajectory a time-scaled copy of the Default trajectory,
            // including when the caller supplied an initial velocity, so
            // Slow never settles before Default and Fast never after it.
            let physical_velocity = self.velocity * speed;
            self.integrate(dt, stiffness, damping, physical_velocity);
            self.velocity /= speed;
        }

        if self.position_resting() && self.velocity.abs() <= self.velocity_threshold() {
            self.snap_to_target();
        }
    }

    fn integrate(&mut self, dt: f32, stiffness: f32, damping: f32, initial_velocity: f32) {
        let displacement = (self.value - self.target) as f64;
        let velocity = initial_velocity as f64;
        let k = stiffness as f64;
        let d = damping as f64;
        let t = dt as f64;
        let discriminant = d * d - 4.0 * k;

        let (next_displacement, next_velocity) = if discriminant < 0.0 {
            let decay = d / 2.0;
            let angular = (k - decay * decay).sqrt();
            let envelope = (-decay * t).exp();
            let cos = (angular * t).cos();
            let sin = (angular * t).sin();
            let coefficient = (velocity + decay * displacement) / angular;
            let next = envelope * (displacement * cos + coefficient * sin);
            let next_velocity = envelope
                * (-decay * (displacement * cos + coefficient * sin)
                    + (-displacement * angular * sin + coefficient * angular * cos));
            (next, next_velocity)
        } else if discriminant == 0.0 {
            let root = d / 2.0;
            let a = displacement;
            let b = velocity + root * displacement;
            let envelope = (-root * t).exp();
            ((a + b * t) * envelope, (b - root * (a + b * t)) * envelope)
        } else {
            let root = discriminant.sqrt();
            let r1 = (-d + root) / 2.0;
            let r2 = (-d - root) / 2.0;
            let a = (velocity - r2 * displacement) / (r1 - r2);
            let b = displacement - a;
            let e1 = (r1 * t).exp();
            let e2 = (r2 * t).exp();
            (a * e1 + b * e2, a * r1 * e1 + b * r2 * e2)
        };

        self.value = self.target + next_displacement as f32;
        self.velocity = next_velocity as f32;
    }
}

impl Default for Sprung {
    fn default() -> Self {
        Self::new(0.0, 0.0)
    }
}

/// Backwards-compatible name for the spring primitive.
pub type Spring = Sprung;
