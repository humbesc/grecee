//! Smoothed (squircle) corners as an alternative to round corners.
//!
//! Responsibility: one set of `smooth*` builders, so shapes laid over one
//! another share one curve. The radius is the size the corner has to the eye;
//! a corner that fills half of its element stays a true arc, so capsules and
//! circles are unchanged. Windows' own corners keep `rounded`, since the
//! compositor cuts them along an arc. Pass radii from `Metrics`, which
//! `Rounding` already sets, so the user's rounding choice drives the curve:
//! `Rounding::Square` gives radius 0 and therefore sharp corners.
//!
//! ```ignore
//! div().smooth(px(cx.theme().metrics.radius_md))
//! ```

use gpui::{Pixels, Styled};

/// Corners that ease into the edges beside them instead of turning into an arc at once.
pub trait Smooth: Styled + Sized {
    /// Smooths all four corners.
    fn smooth(self, radius: Pixels) -> Self {
        self.rounded(radius).squircle()
    }

    /// Smooths the top corners.
    fn smooth_t(self, radius: Pixels) -> Self {
        self.rounded_t(radius).squircle()
    }

    /// Smooths the bottom corners.
    fn smooth_b(self, radius: Pixels) -> Self {
        self.rounded_b(radius).squircle()
    }

    /// Smooths the left corners.
    fn smooth_l(self, radius: Pixels) -> Self {
        self.rounded_l(radius).squircle()
    }

    /// Smooths the right corners.
    fn smooth_r(self, radius: Pixels) -> Self {
        self.rounded_r(radius).squircle()
    }

    /// Smooths the top-left corner.
    fn smooth_tl(self, radius: Pixels) -> Self {
        self.rounded_tl(radius).squircle()
    }

    /// Smooths the top-right corner.
    fn smooth_tr(self, radius: Pixels) -> Self {
        self.rounded_tr(radius).squircle()
    }

    /// Smooths the bottom-left corner.
    fn smooth_bl(self, radius: Pixels) -> Self {
        self.rounded_bl(radius).squircle()
    }

    /// Smooths the bottom-right corner.
    fn smooth_br(self, radius: Pixels) -> Self {
        self.rounded_br(radius).squircle()
    }
}

impl<E: Styled> Smooth for E {}

#[cfg(test)]
mod tests {
    use gpui::{div, px};

    use super::*;

    #[test]
    fn smooth_sets_radius_and_full_smoothing() {
        let mut element = div().smooth(px(10.0));
        assert_eq!(element.style().corner_smoothing, Some(1.0));
        assert!(element.style().corner_radii.top_left.is_some());
    }
}
