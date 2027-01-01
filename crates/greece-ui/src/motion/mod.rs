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

mod effects;
mod settings;
mod smooth;
mod spring;

#[cfg(test)]
mod tests;

pub use effects::{Entrance, Exit, crossfade_opacity};
pub use settings::{
    DEFAULT_EFFECT_DURATION, MotionPace, MotionSettings, ReduceMotion, set_motion_pace,
    set_reduce_motion,
};
#[allow(deprecated)]
pub use smooth::LayoutProperty;
pub use smooth::{Smooth, SmoothProperty};
pub use spring::{DEFAULT_DAMPING, DEFAULT_STIFFNESS, DEFAULT_THRESHOLD, Spring, Sprung};

use gpui::Window;

/// Requests the next animation frame when `animating` is true.
pub fn request_frame_if_needed(window: &Window, animating: bool) {
    if animating {
        window.request_animation_frame();
    }
}
