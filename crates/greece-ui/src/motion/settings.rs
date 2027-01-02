//! Global motion preferences: pace, reduced motion, and effect duration.

use gpui::{App, Global};
use std::time::Duration;

/// Default entrance/exit duration.
pub const DEFAULT_EFFECT_DURATION: Duration = Duration::from_millis(250);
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
    #[deprecated(note = "use `ReduceMotion::Reduce`")]
    #[allow(non_upper_case_globals)]
    pub const On: Self = Self::Reduce;
    /// Alias for [`ReduceMotion::NoPreference`].
    #[deprecated(note = "use `ReduceMotion::NoPreference`")]
    #[allow(non_upper_case_globals)]
    pub const Off: Self = Self::NoPreference;
    /// Alias for [`ReduceMotion::Reduce`].
    #[deprecated(note = "use `ReduceMotion::Reduce`")]
    #[allow(non_upper_case_globals)]
    pub const Enabled: Self = Self::Reduce;
    /// Alias for [`ReduceMotion::NoPreference`].
    #[deprecated(note = "use `ReduceMotion::NoPreference`")]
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

/// `cx.motion_settings()`: the current [`MotionSettings`], so components do not
/// read the globals themselves (design 6.10).
pub trait MotionContextExt {
    /// The application-wide motion settings.
    fn motion_settings(&self) -> MotionSettings;
}

impl MotionContextExt for App {
    fn motion_settings(&self) -> MotionSettings {
        MotionSettings::from_app(self)
    }
}
