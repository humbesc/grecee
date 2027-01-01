//! [`HoverFade`]: fades a hover fill in and out instead of switching it.
//!
//! Single responsibility: the animated `0..=1` amount of a hover highlight.
//!
//! ```ignore
//! // in the owner's state:  fade: HoverFade::new(cx.theme().metrics.motion.hover_ms)
//! fade.set_hovered(is_hovered);
//! fade.advance(clock.tick(Instant::now()), &MotionSettings::from_app(cx));
//! let fill = fade.fill(theme.hover_fill);
//! ```

use std::time::Duration;

use gpui::{Hsla, Window};

use super::ramp::Ramp;
use super::{MotionSettings, request_frame_if_needed};

/// Animated hover amount. Caller-owned state; stateless to render.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoverFade {
    ramp: Ramp,
}

impl HoverFade {
    /// Creates an un-hovered fade that takes `duration_ms` each way
    /// (normally `theme.metrics.motion.hover_ms`).
    pub fn new(duration_ms: u32) -> Self {
        let d = Duration::from_millis(duration_ms.into());
        Self {
            ramp: Ramp::new(false, d, d),
        }
    }

    /// Sets whether the pointer is over the element.
    pub fn set_hovered(&mut self, hovered: bool) {
        self.ramp.set_on(hovered);
    }

    /// Whether the pointer is over the element.
    pub fn hovered(&self) -> bool {
        self.ramp.is_on()
    }

    /// Moves time forward by `dt` seconds.
    pub fn advance(&mut self, dt: f32, settings: &MotionSettings) {
        self.ramp.advance(dt, settings);
    }

    /// Requests another frame while the fade is moving.
    pub fn request_frame(&self, window: &Window) {
        request_frame_if_needed(window, !self.resting());
    }

    /// True when the fade has reached its target.
    pub fn resting(&self) -> bool {
        self.ramp.resting()
    }

    /// Eased amount, 0 (not hovered) to 1 (fully hovered).
    pub fn amount(&self) -> f32 {
        self.ramp.eased()
    }

    /// `color` with its alpha scaled by [`HoverFade::amount`].
    pub fn fill(&self, color: Hsla) -> Hsla {
        Hsla {
            a: color.a * self.amount(),
            ..color
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::ReduceMotion;
    use gpui::hsla;

    #[test]
    fn fades_in_then_out_and_scales_alpha() {
        let s = MotionSettings::default();
        let mut f = HoverFade::new(100);
        assert_eq!(f.amount(), 0.0);
        f.set_hovered(true);
        f.advance(0.05, &s);
        let mid = f.amount();
        assert!(mid > 0.0 && mid < 1.0 && !f.resting());
        assert!((f.fill(hsla(0.0, 0.0, 0.0, 0.5)).a - 0.5 * mid).abs() < 1e-6);
        f.advance(1.0, &s);
        assert_eq!(f.amount(), 1.0);
        f.set_hovered(false);
        f.advance(1.0, &s);
        assert!(f.resting() && f.amount() == 0.0);
    }

    #[test]
    fn reduced_motion_jumps() {
        let s = MotionSettings::new(Default::default(), ReduceMotion::Reduce);
        let mut f = HoverFade::new(100);
        f.set_hovered(true);
        f.advance(0.0, &s);
        assert_eq!(f.amount(), 1.0);
    }
}
