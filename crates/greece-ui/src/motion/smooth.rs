//! Spring-driven layout property animation.

use gpui::{Div, Pixels, Styled, Window, px};

use super::{MotionPace, MotionSettings, ReduceMotion, Sprung, request_frame_if_needed};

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
#[deprecated(note = "use `SmoothProperty`")]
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
    #[deprecated(note = "use `value`")]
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
