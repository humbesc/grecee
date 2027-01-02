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
//! views appearing and disappearing.
//!
//! Interaction helpers (caller-owned state, advanced by `dt` seconds from a
//! [`FrameClock`]): [`HoverFade`], [`PressScale`], [`Presence`], [`Flight`],
//! [`Cascade`] and [`Springs`], with the easing curves they share.
//!
//! Frame-aware variants of every animation call `window.request_animation_frame()` while the value is still moving.

mod ambient;
mod cascade;
mod channel;
mod clock;
mod easing;
mod effects;
mod flight;
mod hover;
mod presence;
mod press;
mod ramp;
mod settings;
mod smooth;
mod spring;
mod springs;

#[cfg(test)]
mod tests;

pub use ambient::{ambient_phase, phase_at, redraw_interval};
pub use cascade::Cascade;
pub use channel::Channel;
pub use clock::FrameClock;
pub use easing::{CubicBezier, ease_in_out_cubic, ease_out_cubic, ease_out_expo, smoothstep};
pub use effects::{Entrance, Exit, crossfade_opacity};
pub use flight::{Flight, FlightRect};
pub use hover::HoverFade;
pub use presence::{Presence, PresencePhase};
pub use press::{PressScale, PressStrength};
pub use settings::{
    MotionContextExt,
    DEFAULT_EFFECT_DURATION, MotionPace, MotionSettings, ReduceMotion, set_motion_pace,
    set_reduce_motion,
};
#[allow(deprecated)]
pub use smooth::LayoutProperty;
pub use smooth::{Smooth, SmoothProperty};
pub use spring::{DEFAULT_DAMPING, DEFAULT_STIFFNESS, DEFAULT_THRESHOLD, Spring, Sprung};
pub use springs::{Settling, Springs};

use gpui::Window;

/// Requests the next animation frame when `animating` is true.
pub fn request_frame_if_needed(window: &Window, animating: bool) {
    if animating {
        window.request_animation_frame();
    }
}
