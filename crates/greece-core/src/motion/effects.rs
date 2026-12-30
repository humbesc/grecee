//! Entrance and exit effects plus theme cross-fades.

use gpui::{App, Div, Styled, Window, point, px};
use std::time::Duration;

use super::{MotionPace, MotionSettings, ReduceMotion, request_frame_if_needed};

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
