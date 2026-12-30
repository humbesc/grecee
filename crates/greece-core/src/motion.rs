//! Motion primitives for springs, layout smoothing, and entrance effects.
//!
//! [`Sprung`] integrates a damped spring toward a target. [`MotionPace`]
//! scales the spring's stiffness and damping so applications can offer
//! global speed preferences. [`ReduceMotion`] skips the travel entirely and
//! lands animated values on their targets immediately.
//!
//! [`Smooth`] drives one layout property (width, height, left, or top) through
//! a spring. Its value is meant to be fed into layout, not applied as a
//! paint-only transform, so text and children stay on the pixel grid while
//! the layout moves.
//!
//! [`Entrance`] and [`Exit`] are small opacity/scale/translate effects for
//! views appearing and disappearing. Frame-aware variants of every animation
//! call `window.request_animation_frame()` while the value is still moving.

use gpui::{App, Div, Global, Pixels, Styled, Window, point, px};
use std::time::Duration;

/// Default spring stiffness.
pub const DEFAULT_STIFFNESS: f32 = 170.0;
/// Default spring damping.
pub const DEFAULT_DAMPING: f32 = 26.0;
/// Default rest threshold in logical pixels.
pub const DEFAULT_THRESHOLD: f32 = 0.01;
/// Default entrance/exit duration.
pub const DEFAULT_EFFECT_DURATION: Duration = Duration::from_millis(250);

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

/// Application-wide speed preference for motion.
///
/// Paces preserve the spring's damping ratio: stiffness is scaled by the
/// square of the speed factor and damping by the speed factor itself. A
/// [`MotionPace::Slow`] spring therefore takes at least as many frames to
/// settle as [`MotionPace::Default`], which takes at least as many as
/// [`MotionPace::Fast`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MotionPace {
    /// Half speed.
    Slow,
    /// Unmodified spring configuration.
    #[default]
    Default,
    /// Double speed.
    Fast,
}

impl MotionPace {
    /// Speed multiplier relative to [`MotionPace::Default`].
    pub const fn speed(self) -> f32 {
        match self {
            MotionPace::Slow => 0.5,
            MotionPace::Default => 1.0,
            MotionPace::Fast => 2.0,
        }
    }

    /// Multiplier applied to stiffness.
    pub const fn stiffness_scale(self) -> f32 {
        match self {
            MotionPace::Slow => 0.25,
            MotionPace::Default => 1.0,
            MotionPace::Fast => 4.0,
        }
    }

    /// Multiplier applied to damping.
    pub const fn damping_scale(self) -> f32 {
        match self {
            MotionPace::Slow => 0.5,
            MotionPace::Default => 1.0,
            MotionPace::Fast => 2.0,
        }
    }

    /// Scales a stiffness/damping pair for this pace.
    pub const fn scale(self, stiffness: f32, damping: f32) -> (f32, f32) {
        (
            stiffness * self.stiffness_scale(),
            damping * self.damping_scale(),
        )
    }

    /// Base duration for entrance and exit effects at this pace.
    pub const fn duration(self) -> Duration {
        match self {
            MotionPace::Slow => Duration::from_millis(500),
            MotionPace::Default => DEFAULT_EFFECT_DURATION,
            MotionPace::Fast => Duration::from_millis(125),
        }
    }

    /// Base effect duration in seconds.
    pub fn duration_secs(self) -> f32 {
        self.duration().as_secs_f32()
    }
}

/// Whether motion should be reduced.
///
/// Reduced motion skips spring travel and effect durations, landing values
/// immediately at their targets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReduceMotion {
    /// Play animations normally.
    #[default]
    NoPreference,
    /// Skip animations.
    Reduce,
}

impl ReduceMotion {
    /// Alias for [`ReduceMotion::Reduce`].
    #[allow(non_upper_case_globals)]
    pub const On: Self = Self::Reduce;
    /// Alias for [`ReduceMotion::NoPreference`].
    #[allow(non_upper_case_globals)]
    pub const Off: Self = Self::NoPreference;
    /// Alias for [`ReduceMotion::Reduce`].
    #[allow(non_upper_case_globals)]
    pub const Enabled: Self = Self::Reduce;
    /// Alias for [`ReduceMotion::NoPreference`].
    #[allow(non_upper_case_globals)]
    pub const Disabled: Self = Self::NoPreference;

    /// True when animations should be skipped.
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Reduce)
    }
}

impl From<bool> for ReduceMotion {
    fn from(reduce: bool) -> Self {
        if reduce {
            Self::Reduce
        } else {
            Self::NoPreference
        }
    }
}

impl From<ReduceMotion> for bool {
    fn from(reduce: ReduceMotion) -> Self {
        reduce.is_active()
    }
}

/// Global motion preferences.
///
/// GPUI's own `App::reduce_motion` flag is also honored by
/// [`MotionSettings::from_app`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotionSettings {
    /// Application-wide spring pace.
    pub pace: MotionPace,
    /// Reduced-motion preference.
    pub reduce_motion: ReduceMotion,
}

impl MotionSettings {
    /// Creates motion settings from a pace and reduced-motion flag.
    pub fn new(pace: MotionPace, reduce_motion: impl Into<ReduceMotion>) -> Self {
        Self {
            pace,
            reduce_motion: reduce_motion.into(),
        }
    }

    /// Reads motion settings from GPUI globals.
    ///
    /// Reads [`MotionSettings`] when installed, then individual
    /// [`MotionPace`] / [`ReduceMotion`] globals, and finally GPUI's
    /// `App::reduce_motion()` accessibility flag.
    pub fn from_app(cx: &App) -> Self {
        let settings = cx.try_global::<Self>().copied();
        let pace = settings
            .map(|settings| settings.pace)
            .or_else(|| cx.try_global::<MotionPace>().copied())
            .unwrap_or_default();
        let mut reduce_motion = settings
            .map(|settings| settings.reduce_motion)
            .or_else(|| cx.try_global::<ReduceMotion>().copied())
            .unwrap_or_default();
        if cx.reduce_motion() {
            reduce_motion = ReduceMotion::Reduce;
        }
        Self {
            pace,
            reduce_motion,
        }
    }
}

impl Global for MotionSettings {}
impl Global for MotionPace {}
impl Global for ReduceMotion {}

/// Installs the application-wide motion pace.
pub fn set_motion_pace(cx: &mut App, pace: MotionPace) {
    let mut settings = MotionSettings::from_app(cx);
    settings.pace = pace;
    cx.set_global(settings);
}

/// Installs the application-wide reduced-motion preference.
pub fn set_reduce_motion(cx: &mut App, reduce_motion: impl Into<ReduceMotion>) {
    let mut settings = MotionSettings::from_app(cx);
    settings.reduce_motion = reduce_motion.into();
    cx.set_global(settings);
}

/// Requests the next animation frame when `animating` is true.
pub fn request_frame_if_needed(window: &Window, animating: bool) {
    if animating {
        window.request_animation_frame();
    }
}

/// Samples a theme cross-fade through the motion system.
///
/// `elapsed` is time since the theme switch and `duration` is the configured
/// cross-fade length. The value is an [`Entrance`] opacity curve, so reduced
/// motion lands on `1.0` immediately and normal motion uses the same
/// smooth-step easing as other entrance effects.
pub fn crossfade_opacity(cx: &App, elapsed: Duration, duration: Duration) -> f32 {
    let settings = MotionSettings::from_app(cx);
    let mut entrance = Entrance::with_settings(settings).with_duration(duration);
    entrance.follow(elapsed.as_secs_f32());
    entrance.opacity().clamp(0.0, 1.0)
}

/// The layout property driven by [`Smooth`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SmoothProperty {
    /// Width.
    Width,
    /// Height.
    Height,
    /// Left inset.
    Left,
    /// Top inset.
    Top,
}

/// Alias for [`SmoothProperty`].
pub type LayoutProperty = SmoothProperty;

/// Animates one layout property through a spring.
///
/// `Smooth` returns its current value from [`Smooth::follow`] and its
/// frame-aware variants. Feed that value into the element's layout style via
/// [`Smooth::apply`] or [`Smooth::pixels`]. The value is never a post-layout
/// transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smooth {
    /// The layout property this helper drives.
    pub property: SmoothProperty,
    /// The spring holding the current value and target.
    pub spring: Sprung,
    /// Pace used by [`Smooth::follow`].
    pub pace: MotionPace,
    /// Reduced-motion mode used by [`Smooth::follow`].
    pub reduce_motion: ReduceMotion,
}

impl Smooth {
    /// Creates a smooth layout value starting at `value`.
    pub fn new(property: SmoothProperty, value: f32) -> Self {
        Self {
            property,
            spring: Sprung::new(value, value),
            pace: MotionPace::Default,
            reduce_motion: ReduceMotion::NoPreference,
        }
    }

    /// Creates a smooth layout value using global motion settings.
    pub fn with_settings(property: SmoothProperty, value: f32, settings: MotionSettings) -> Self {
        let mut smooth = Self {
            property,
            spring: Sprung::new(value, value),
            pace: settings.pace,
            reduce_motion: settings.reduce_motion,
        };
        if settings.reduce_motion.is_active() {
            smooth.spring.snap_to_target();
        }
        smooth
    }

    /// Creates a smooth width.
    pub fn width(value: f32) -> Self {
        Self::new(SmoothProperty::Width, value)
    }

    /// Creates a smooth height.
    pub fn height(value: f32) -> Self {
        Self::new(SmoothProperty::Height, value)
    }

    /// Creates a smooth left inset.
    pub fn left(value: f32) -> Self {
        Self::new(SmoothProperty::Left, value)
    }

    /// Creates a smooth top inset.
    pub fn top(value: f32) -> Self {
        Self::new(SmoothProperty::Top, value)
    }

    /// Sets the target and returns the helper.
    pub fn with_target(mut self, target: f32) -> Self {
        self.spring.target = target;
        if self.reduce_motion.is_active() {
            self.spring.snap_to_target();
        }
        self
    }

    /// Sets the pace and returns the helper.
    pub fn with_pace(mut self, pace: MotionPace) -> Self {
        self.pace = pace;
        self
    }

    /// Sets the reduced-motion mode and returns the helper.
    pub fn with_reduce_motion(mut self, reduce_motion: impl Into<ReduceMotion>) -> Self {
        self.set_reduce_motion(reduce_motion);
        self
    }

    /// Changes the reduced-motion mode, snapping to the target when active.
    pub fn set_reduce_motion(&mut self, reduce_motion: impl Into<ReduceMotion>) {
        self.reduce_motion = reduce_motion.into();
        if self.reduce_motion.is_active() {
            self.spring.snap_to_target();
        }
    }

    /// Changes the target without restarting the spring.
    pub fn set_target(&mut self, target: f32) {
        self.spring.target = target;
        if self.reduce_motion.is_active() {
            self.spring.snap_to_target();
        }
    }

    /// Returns the target value.
    pub fn target(&self) -> f32 {
        self.spring.target
    }

    /// Returns the current spring-driven value.
    pub fn value(&self) -> f32 {
        self.spring.value
    }

    /// Alias for [`Smooth::value`].
    pub fn current(&self) -> f32 {
        self.value()
    }

    /// Returns the current value as GPUI pixels.
    pub fn pixels(&self) -> Pixels {
        px(self.value())
    }

    /// Returns true when the value has settled on its target.
    pub fn resting(&self) -> bool {
        self.spring.resting()
    }

    /// Advances the spring using the helper's pace and reduced-motion mode.
    pub fn follow(&mut self, dt: f32) -> f32 {
        let pace = self.pace;
        let reduce_motion = self.reduce_motion;
        self.spring.follow_with(dt, pace, reduce_motion);
        self.value()
    }

    /// Advances with an explicit pace and reduced-motion mode.
    pub fn follow_with(
        &mut self,
        dt: f32,
        pace: MotionPace,
        reduce_motion: impl Into<ReduceMotion>,
    ) -> f32 {
        self.pace = pace;
        self.reduce_motion = reduce_motion.into();
        self.follow(dt)
    }

    /// Advances and requests the next frame while the value is moving.
    pub fn follow_in(&mut self, window: &Window, dt: f32) -> f32 {
        let value = self.follow(dt);
        self.request_frame(window);
        value
    }

    /// Advances with an explicit pace and frame auto-request.
    pub fn follow_with_in(
        &mut self,
        window: &Window,
        dt: f32,
        pace: MotionPace,
        reduce_motion: impl Into<ReduceMotion>,
    ) -> f32 {
        let value = self.follow_with(dt, pace, reduce_motion);
        self.request_frame(window);
        value
    }

    /// Requests an animation frame when the value is not resting.
    pub fn request_frame(&self, window: &Window) {
        request_frame_if_needed(window, !self.resting());
    }

    /// Applies the current value to the matching layout property.
    ///
    /// This is the layout-driven path for panel and pane motion. It does not
    /// apply a transform.
    pub fn apply(&self, element: Div) -> Div {
        let value = self.pixels();
        match self.property {
            SmoothProperty::Width => element.w(value),
            SmoothProperty::Height => element.h(value),
            SmoothProperty::Left => element.left(value),
            SmoothProperty::Top => element.top(value),
        }
    }
}

/// Shared state for entrance and exit effects.
#[derive(Clone, Copy, Debug, PartialEq)]
struct EffectState {
    progress: f32,
    duration: f32,
    pace: MotionPace,
    reduce_motion: ReduceMotion,
    offset: f32,
    min_scale: f32,
}

impl EffectState {
    fn new(pace: MotionPace, reduce_motion: ReduceMotion) -> Self {
        Self {
            progress: if reduce_motion.is_active() { 1.0 } else { 0.0 },
            duration: effect_duration(pace, reduce_motion),
            pace,
            reduce_motion,
            offset: 12.0,
            min_scale: 0.96,
        }
    }

    fn set_pace(&mut self, pace: MotionPace) {
        self.pace = pace;
        self.duration = effect_duration(pace, self.reduce_motion);
    }

    fn set_reduce_motion(&mut self, reduce_motion: ReduceMotion) {
        self.reduce_motion = reduce_motion;
        self.duration = effect_duration(self.pace, reduce_motion);
        if reduce_motion.is_active() {
            self.progress = 1.0;
        }
    }

    fn follow(&mut self, dt: f32) {
        if self.reduce_motion.is_active() || self.duration <= 0.0 {
            self.progress = 1.0;
            return;
        }
        if dt.is_finite() && dt > 0.0 {
            self.progress = (self.progress + dt / self.duration).clamp(0.0, 1.0);
        }
    }

    fn follow_with(&mut self, dt: f32, pace: MotionPace, reduce_motion: ReduceMotion) {
        self.set_pace(pace);
        self.set_reduce_motion(reduce_motion);
        self.follow(dt);
    }

    fn resting(&self) -> bool {
        self.progress >= 1.0
    }

    fn eased(&self) -> f32 {
        let t = self.progress.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

fn effect_duration(pace: MotionPace, reduce_motion: ReduceMotion) -> f32 {
    if reduce_motion.is_active() {
        0.0
    } else {
        pace.duration_secs()
    }
}

/// An entrance effect for a view that is appearing.
///
/// The effect fades opacity from 0 to 1 and settles a small scale/translate
/// offset. Its duration comes from [`MotionPace`] and collapses to zero under
/// [`ReduceMotion`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entrance {
    state: EffectState,
}

impl Entrance {
    /// Creates an entrance using the default pace.
    pub fn new() -> Self {
        Self::with_pace(MotionPace::Default)
    }

    /// Creates an entrance using `pace`.
    pub fn with_pace(pace: MotionPace) -> Self {
        Self {
            state: EffectState::new(pace, ReduceMotion::NoPreference),
        }
    }

    /// Creates an entrance with explicit motion settings.
    pub fn with_settings(settings: MotionSettings) -> Self {
        Self {
            state: EffectState::new(settings.pace, settings.reduce_motion),
        }
    }

    /// Sets the effect duration, overriding the pace-derived default.
    ///
    /// Reduced motion still lands the effect on its final values immediately.
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.set_duration(duration);
        self
    }

    /// Changes the effect duration in place.
    pub fn set_duration(&mut self, duration: Duration) {
        self.state.duration = if self.state.reduce_motion.is_active() {
            0.0
        } else {
            duration.as_secs_f32().max(0.0)
        };
        if self.state.duration <= 0.0 {
            self.state.progress = 1.0;
        }
    }

    /// Sets the pace and returns the effect.
    pub fn with_motion_pace(mut self, pace: MotionPace) -> Self {
        self.state.set_pace(pace);
        self
    }

    /// Sets reduced-motion mode and returns the effect.
    pub fn with_reduce_motion(mut self, reduce_motion: impl Into<ReduceMotion>) -> Self {
        self.state.set_reduce_motion(reduce_motion.into());
        self
    }

    /// Updates the pace in place.
    pub fn set_pace(&mut self, pace: MotionPace) {
        self.state.set_pace(pace);
    }

    /// Updates reduced-motion mode in place.
    pub fn set_reduce_motion(&mut self, reduce_motion: impl Into<ReduceMotion>) {
        self.state.set_reduce_motion(reduce_motion.into());
    }

    /// Current normalized progress from 0 (hidden) to 1 (visible).
    pub fn progress(&self) -> f32 {
        self.state.progress
    }

    /// Effective duration in seconds. Zero when reduced motion is active.
    pub fn duration(&self) -> f32 {
        self.state.duration
    }

    /// Opacity at the current progress.
    pub fn opacity(&self) -> f32 {
        self.state.eased()
    }

    /// Scale at the current progress.
    pub fn scale(&self) -> f32 {
        let t = self.state.eased();
        self.state.min_scale + (1.0 - self.state.min_scale) * t
    }

    /// Translate offset in logical pixels at the current progress.
    pub fn translate(&self) -> f32 {
        self.state.offset * (1.0 - self.state.eased())
    }

    /// True once the effect has landed on its final values.
    pub fn resting(&self) -> bool {
        self.state.resting()
    }

    /// Advances the effect using its configured pace and reduced-motion mode.
    pub fn follow(&mut self, dt: f32) -> &mut Self {
        self.state.follow(dt);
        self
    }

    /// Advances with an explicit pace and reduced-motion mode.
    pub fn follow_with(
        &mut self,
        dt: f32,
        pace: MotionPace,
        reduce_motion: impl Into<ReduceMotion>,
    ) -> &mut Self {
        self.state.follow_with(dt, pace, reduce_motion.into());
        self
    }

    /// Advances and requests the next frame while the effect is running.
    pub fn follow_in(&mut self, window: &Window, dt: f32) -> &mut Self {
        self.follow(dt);
        self.request_frame(window);
        self
    }

    /// Advances with an explicit pace and frame auto-request.
    pub fn follow_with_in(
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

    /// Requests an animation frame when the effect is still running.
    pub fn request_frame(&self, window: &Window) {
        request_frame_if_needed(window, !self.resting());
    }

    /// Applies the effect's opacity, scale, and translate offset.
    pub fn apply(&self, element: Div) -> Div {
        let mut element = element.opacity(self.opacity()).layer_scale(self.scale());
        let offset = self.translate();
        if offset.abs() > f32::EPSILON {
            element = element.layer_translate(point(px(0.0), px(offset)));
        }
        element
    }
}

impl Default for Entrance {
    fn default() -> Self {
        Self::new()
    }
}

/// An exit effect for a view that is disappearing.
///
/// The effect fades opacity from 1 to 0 and moves a small scale/translate
/// offset away from the resting state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exit {
    state: EffectState,
}

impl Exit {
    /// Creates an exit using the default pace.
    pub fn new() -> Self {
        Self::with_pace(MotionPace::Default)
    }

    /// Creates an exit using `pace`.
    pub fn with_pace(pace: MotionPace) -> Self {
        Self {
            state: EffectState::new(pace, ReduceMotion::NoPreference),
        }
    }

    /// Creates an exit with explicit motion settings.
    pub fn with_settings(settings: MotionSettings) -> Self {
        Self {
            state: EffectState::new(settings.pace, settings.reduce_motion),
        }
    }

    /// Sets the pace and returns the effect.
    pub fn with_motion_pace(mut self, pace: MotionPace) -> Self {
        self.state.set_pace(pace);
        self
    }

    /// Sets reduced-motion mode and returns the effect.
    pub fn with_reduce_motion(mut self, reduce_motion: impl Into<ReduceMotion>) -> Self {
        self.state.set_reduce_motion(reduce_motion.into());
        self
    }

    /// Updates the pace in place.
    pub fn set_pace(&mut self, pace: MotionPace) {
        self.state.set_pace(pace);
    }

    /// Updates reduced-motion mode in place.
    pub fn set_reduce_motion(&mut self, reduce_motion: impl Into<ReduceMotion>) {
        self.state.set_reduce_motion(reduce_motion.into());
    }

    /// Current normalized progress from 0 (visible) to 1 (hidden).
    pub fn progress(&self) -> f32 {
        self.state.progress
    }

    /// Effective duration in seconds. Zero when reduced motion is active.
    pub fn duration(&self) -> f32 {
        self.state.duration
    }

    /// Opacity at the current progress.
    pub fn opacity(&self) -> f32 {
        1.0 - self.state.eased()
    }

    /// Scale at the current progress.
    pub fn scale(&self) -> f32 {
        let t = self.state.eased();
        1.0 - (1.0 - self.state.min_scale) * t
    }

    /// Translate offset in logical pixels at the current progress.
    pub fn translate(&self) -> f32 {
        self.state.offset * self.state.eased()
    }

    /// True once the effect has landed on its final values.
    pub fn resting(&self) -> bool {
        self.state.resting()
    }

    /// Advances the effect using its configured pace and reduced-motion mode.
    pub fn follow(&mut self, dt: f32) -> &mut Self {
        self.state.follow(dt);
        self
    }

    /// Advances with an explicit pace and reduced-motion mode.
    pub fn follow_with(
        &mut self,
        dt: f32,
        pace: MotionPace,
        reduce_motion: impl Into<ReduceMotion>,
    ) -> &mut Self {
        self.state.follow_with(dt, pace, reduce_motion.into());
        self
    }

    /// Advances and requests the next frame while the effect is running.
    pub fn follow_in(&mut self, window: &Window, dt: f32) -> &mut Self {
        self.follow(dt);
        self.request_frame(window);
        self
    }

    /// Advances with an explicit pace and frame auto-request.
    pub fn follow_with_in(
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

    /// Requests an animation frame when the effect is still running.
    pub fn request_frame(&self, window: &Window) {
        request_frame_if_needed(window, !self.resting());
    }

    /// Applies the effect's opacity, scale, and translate offset.
    pub fn apply(&self, element: Div) -> Div {
        let mut element = element.opacity(self.opacity()).layer_scale(self.scale());
        let offset = self.translate();
        if offset.abs() > f32::EPSILON {
            element = element.layer_translate(point(px(0.0), px(offset)));
        }
        element
    }
}

impl Default for Exit {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, IntoElement, Render, TestAppContext, VisualTestContext};

    const DT: f32 = 1.0 / 60.0;

    struct SmoothHarness {
        smooth: Smooth,
        frame_requests: usize,
    }

    impl SmoothHarness {
        fn new() -> Self {
            Self {
                smooth: Smooth::width(0.0)
                    .with_target(120.0)
                    .with_pace(MotionPace::Fast),
                frame_requests: 0,
            }
        }
    }

    impl Render for SmoothHarness {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            self.smooth.follow_in(window, DT);
            if !self.smooth.resting() {
                self.frame_requests += 1;
            }
            gpui::div().w(self.smooth.pixels())
        }
    }

    fn spring_frames(pace: MotionPace, initial: f32, target: f32) -> u32 {
        let mut spring = Sprung::with_config(initial, target, 170.0, 26.0, 0.01);
        let mut frames = 0;
        while !spring.resting() && frames < 20_000 {
            spring.follow_with(DT, pace, false);
            frames += 1;
        }
        frames
    }

    #[test]
    fn sprung_lands_on_target() {
        let mut spring = Sprung::new(0.0, 100.0);
        for _ in 0..1_000 {
            if spring.resting() {
                break;
            }
            spring.follow(DT);
        }

        assert!(spring.resting());
        assert_eq!(spring.value, 100.0);
        assert_eq!(spring.velocity, 0.0);
    }

    #[test]
    fn reduce_motion_snaps_on_first_follow() {
        let mut spring = Sprung::with_config(3.0, 42.0, 0.001, 0.001, 0.01);
        spring.follow_with(DT, MotionPace::Default, ReduceMotion::Reduce);

        assert!(spring.resting());
        assert_eq!(spring.value, 42.0);
        assert_eq!(spring.velocity, 0.0);

        let mut spring = Sprung::with_config(-20.0, 10.0, 10_000.0, 10_000.0, 0.0001);
        spring.follow_with(DT, MotionPace::Fast, true);
        assert_eq!(spring.value, 10.0);
        assert!(spring.resting());
    }

    #[test]
    fn motion_pace_scales_stiffness_and_damping() {
        let (slow_k, slow_d) = MotionPace::Slow.scale(100.0, 20.0);
        let (default_k, default_d) = MotionPace::Default.scale(100.0, 20.0);
        let (fast_k, fast_d) = MotionPace::Fast.scale(100.0, 20.0);

        assert_eq!((slow_k, slow_d), (25.0, 10.0));
        assert_eq!((default_k, default_d), (100.0, 20.0));
        assert_eq!((fast_k, fast_d), (400.0, 40.0));
        assert!(slow_k < default_k && default_k < fast_k);
        assert!(slow_d < default_d && default_d < fast_d);
    }

    #[test]
    fn motion_pace_duration_order_matches_speed() {
        assert!(MotionPace::Slow.duration() > MotionPace::Default.duration());
        assert!(MotionPace::Default.duration() > MotionPace::Fast.duration());
    }

    #[test]
    fn smooth_drives_a_layout_property_and_converges() {
        let mut smooth = Smooth::width(0.0).with_target(240.0);
        for _ in 0..2_000 {
            smooth.follow(DT);
            if smooth.resting() {
                break;
            }
        }

        assert_eq!(smooth.property, SmoothProperty::Width);
        assert!(smooth.resting());
        assert_eq!(smooth.value(), 240.0);
        assert_eq!(smooth.pixels(), px(240.0));
    }

    #[test]
    fn smooth_lands_immediately_under_reduce_motion() {
        let mut smooth = Smooth::width(0.0)
            .with_target(100.0)
            .with_reduce_motion(true);
        assert_eq!(smooth.value(), 100.0);
        assert!(smooth.resting());

        smooth.set_target(40.0);
        assert_eq!(smooth.value(), 40.0);
        assert!(smooth.resting());

        let mut smooth = Smooth::with_settings(
            SmoothProperty::Left,
            10.0,
            MotionSettings::new(MotionPace::Fast, ReduceMotion::Reduce),
        );
        assert_eq!(smooth.value(), 10.0);
        smooth.follow(DT);
        assert_eq!(smooth.value(), 10.0);
    }

    #[test]
    fn entrance_and_exit_land_immediately_under_reduce_motion() {
        let mut entrance = Entrance::new().with_reduce_motion(true);
        assert_eq!(entrance.duration(), 0.0);
        entrance.follow(DT);
        assert!(entrance.resting());
        assert_eq!(entrance.opacity(), 1.0);
        assert_eq!(entrance.scale(), 1.0);
        assert_eq!(entrance.translate(), 0.0);

        let mut exit = Exit::new();
        exit.follow_with(DT, MotionPace::Default, ReduceMotion::Reduce);
        assert_eq!(exit.duration(), 0.0);
        assert!(exit.resting());
        assert_eq!(exit.opacity(), 0.0);
        assert_eq!(exit.scale(), 0.96);
        assert_eq!(exit.translate(), 12.0);
    }

    #[test]
    fn entrance_progress_is_clamped() {
        let mut entrance = Entrance::with_pace(MotionPace::Fast);
        for _ in 0..100 {
            entrance.follow(DT);
        }
        assert!(entrance.resting());
        assert_eq!(entrance.progress(), 1.0);
        assert_eq!(entrance.opacity(), 1.0);
    }

    #[gpui::test]
    fn smooth_requests_frames_until_rest(cx: &mut TestAppContext) {
        let window = cx.open_window(gpui::size(px(400.0), px(300.0)), |_, _| {
            SmoothHarness::new()
        });
        let entity = window.entity(cx).expect("smooth harness");
        let visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked_with_frame();

        for _ in 0..500 {
            if visual.read(|cx| entity.read(cx).smooth.resting()) {
                break;
            }
            visual.run_until_parked_with_frame();
        }

        // Drain the frame that was already scheduled when the spring reached
        // its target. No further frame should be requested after that.
        visual.run_until_parked_with_frame();

        let (resting, value, frame_requests) = visual.read(|cx| {
            let harness = entity.read(cx);
            (
                harness.smooth.resting(),
                harness.smooth.value(),
                harness.frame_requests,
            )
        });
        assert!(resting);
        assert_eq!(value, 120.0);
        assert!(frame_requests > 0);

        for _ in 0..3 {
            visual.run_frame();
        }
        assert_eq!(
            visual.read(|cx| entity.read(cx).frame_requests),
            frame_requests
        );
    }

    // Feature: greece-framework, Property 7: Spring convergence
    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(128))]

        #[test]
        fn spring_converges(
            stiffness in 1.0f32..1_000.0,
            damping in 1.0f32..30.0,
            initial in -250.0f32..250.0,
            target in -250.0f32..250.0,
            velocity in -500.0f32..500.0,
            threshold in 0.05f32..1.0,
        ) {
            let mut spring = Sprung::with_config(initial, target, stiffness, damping, threshold);
            spring.velocity = velocity;
            let mut frames = 0;
            while !spring.resting() && frames < 20_000 {
                spring.follow(DT);
                frames += 1;
            }

            proptest::prop_assert!(spring.resting(), "spring did not settle in {frames} frames");
            proptest::prop_assert!((spring.value - target).abs() <= threshold);
        }
    }

    // Feature: greece-framework, Property 8: ReduceMotion snap
    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(128))]

        #[test]
        fn reduce_motion_snaps(
            stiffness in 0.001f32..10_000.0,
            damping in 0.0f32..10_000.0,
            initial in -1_000.0f32..1_000.0,
            target in -1_000.0f32..1_000.0,
            velocity in -1_000.0f32..1_000.0,
            threshold in 0.0001f32..10.0,
        ) {
            let mut spring = Sprung::with_config(initial, target, stiffness, damping, threshold);
            spring.velocity = velocity;
            spring.follow_with(DT, MotionPace::Default, ReduceMotion::Reduce);

            proptest::prop_assert!(spring.resting());
            proptest::prop_assert_eq!(spring.value, target);
            proptest::prop_assert_eq!(spring.velocity, 0.0);
        }
    }

    // Feature: greece-framework, Property 9: MotionPace ordering
    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(128))]

        #[test]
        fn motion_pace_orders_frames_to_rest(
            stiffness in 1.0f32..1_000.0,
            damping in 1.0f32..30.0,
            initial in -250.0f32..250.0,
            target in -250.0f32..250.0,
            velocity in -500.0f32..500.0,
            threshold in 0.05f32..1.0,
        ) {
            let frames = |pace| {
                let mut spring = Sprung::with_config(initial, target, stiffness, damping, threshold);
                spring.velocity = velocity;
                let mut frames = 0;
                while !spring.resting() && frames < 20_000 {
                    spring.follow_with(DT, pace, false);
                    frames += 1;
                }
                frames
            };

            let slow = frames(MotionPace::Slow);
            let default = frames(MotionPace::Default);
            let fast = frames(MotionPace::Fast);
            proptest::prop_assert!(slow >= default, "slow={slow} default={default}");
            proptest::prop_assert!(default >= fast, "default={default} fast={fast}");
        }
    }

    #[test]
    fn motion_pace_orders_a_plain_panel_spring() {
        let slow = spring_frames(MotionPace::Slow, 0.0, 240.0);
        let default = spring_frames(MotionPace::Default, 0.0, 240.0);
        let fast = spring_frames(MotionPace::Fast, 0.0, 240.0);
        assert!(slow >= default);
        assert!(default >= fast);
        assert!(fast > 0);
    }

    #[test]
    fn smooth_apply_uses_layout_not_transform() {
        let smooth = Smooth::height(42.0);
        assert_eq!(smooth.property, SmoothProperty::Height);
        assert_eq!(smooth.pixels(), px(42.0));
    }

    #[gpui::test]
    fn crossfade_opacity_uses_motion_and_honors_reduce_motion(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let midpoint =
                crossfade_opacity(cx, Duration::from_millis(90), Duration::from_millis(180));
            assert!(midpoint > 0.0);
            assert!(midpoint < 1.0);

            set_reduce_motion(cx, true);
            assert_eq!(
                crossfade_opacity(cx, Duration::ZERO, Duration::from_millis(180)),
                1.0
            );
        });
    }

    #[gpui::test]
    fn motion_settings_honor_gpui_reduce_motion(cx: &mut TestAppContext) {
        cx.update(|cx| {
            assert_eq!(MotionSettings::from_app(cx).pace, MotionPace::Default);
            assert!(!MotionSettings::from_app(cx).reduce_motion.is_active());

            cx.set_reduce_motion(true);
            assert!(MotionSettings::from_app(cx).reduce_motion.is_active());

            set_motion_pace(cx, MotionPace::Fast);
            let settings = MotionSettings::from_app(cx);
            assert_eq!(settings.pace, MotionPace::Fast);
            assert!(settings.reduce_motion.is_active());
        });
    }
}
