//! [`PressScale`]: a slight scale-down while pressed.
//!
//! Single responsibility: the animated scale factor of a pressed element.
//!
//! gpui has no paint-time transform, so the scale is applied through layout:
//! [`PressScale::apply`] shrinks the element's size and adds a margin of half
//! the lost size, which keeps it centered and leaves its neighbours still.

use std::time::Duration;

use gpui::{Styled, Window, px};

use super::ramp::Ramp;
use super::{MotionSettings, request_frame_if_needed};

/// Scale of a fully pressed control. Small: buttons must not look like they jump.
const CONTROL_MIN_SCALE: f32 = 0.97;
/// Scale of a fully pressed card. Larger surfaces move less.
const CARD_MIN_SCALE: f32 = 0.985;

/// How strongly an element shrinks when pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressStrength {
    /// Buttons, icon buttons, chips.
    Control,
    /// Cards and list tiles.
    Card,
}

impl PressStrength {
    /// Scale reached when fully pressed.
    pub const fn min_scale(self) -> f32 {
        match self {
            Self::Control => CONTROL_MIN_SCALE,
            Self::Card => CARD_MIN_SCALE,
        }
    }
}

/// Animated press scale. Caller-owned state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressScale {
    ramp: Ramp,
    strength: PressStrength,
}

impl PressScale {
    /// Creates a released scale that takes `duration_ms` each way
    /// (normally `theme.metrics.motion.press_ms`).
    pub fn new(strength: PressStrength, duration_ms: u32) -> Self {
        let d = Duration::from_millis(duration_ms.into());
        Self {
            ramp: Ramp::new(false, d, d),
            strength,
        }
    }

    /// Sets whether the element is pressed.
    pub fn set_pressed(&mut self, pressed: bool) {
        self.ramp.set_on(pressed);
    }

    /// Whether the element is pressed.
    pub fn pressed(&self) -> bool {
        self.ramp.is_on()
    }

    /// Moves time forward by `dt` seconds.
    pub fn advance(&mut self, dt: f32, settings: &MotionSettings) {
        self.ramp.advance(dt, settings);
    }

    /// Requests another frame while the scale is moving.
    pub fn request_frame(&self, window: &Window) {
        request_frame_if_needed(window, !self.resting());
    }

    /// True when the scale has reached its target.
    pub fn resting(&self) -> bool {
        self.ramp.resting()
    }

    /// Current scale, 1 when released down to the strength's minimum.
    pub fn scale(&self) -> f32 {
        1.0 - (1.0 - self.strength.min_scale()) * self.ramp.eased()
    }

    /// Sizes `element` at its natural `width` by `height` (logical pixels)
    /// scaled by [`PressScale::scale`], centered in the same footprint.
    pub fn apply<E: Styled>(&self, element: E, width: f32, height: f32) -> E {
        let s = self.scale();
        element
            .w(px(width * s))
            .h(px(height * s))
            .mx(px(width * (1.0 - s) / 2.0))
            .my(px(height * (1.0 - s) / 2.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_goes_down_to_the_strength_and_back() {
        let s = MotionSettings::default();
        for strength in [PressStrength::Control, PressStrength::Card] {
            let mut p = PressScale::new(strength, 90);
            assert_eq!(p.scale(), 1.0);
            p.set_pressed(true);
            p.advance(1.0, &s);
            assert!((p.scale() - strength.min_scale()).abs() < 1e-6);
            p.set_pressed(false);
            p.advance(1.0, &s);
            assert_eq!(p.scale(), 1.0);
        }
        assert!(PressStrength::Card.min_scale() > PressStrength::Control.min_scale());
    }
}
