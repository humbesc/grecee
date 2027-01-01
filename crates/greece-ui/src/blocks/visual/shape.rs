//! Visual block `Shape`: corner radius and border width from theme metrics.
//!
//! Responsibility: name the radius steps and border kinds once, so a
//! component never reads `metrics.radius_*` or `border_width` by hand.

use gpui::{Styled, px};

use crate::theme::Theme;

/// Corner radius step (`metrics.radius_*`; the px come from the Rounding setting).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum Radius {
    /// Square corners.
    None,
    /// `radius_sm`.
    Sm,
    /// `radius_md`.
    #[default]
    Md,
    /// `radius_lg`.
    Lg,
    /// `radius_full`: a pill or circle.
    Full,
}

impl Radius {
    /// The radius in logical pixels.
    pub fn px(self, theme: &Theme) -> f32 {
        let m = &theme.metrics;
        match self {
            Self::None => 0.0,
            Self::Sm => m.radius_sm,
            Self::Md => m.radius_md,
            Self::Lg => m.radius_lg,
            Self::Full => m.radius_full,
        }
    }
}

/// Border kind.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum Border {
    /// No border.
    #[default]
    None,
    /// One `metrics.border_width` line.
    Hairline,
}

impl Border {
    /// The border width in logical pixels.
    pub fn width(self, theme: &Theme) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Hairline => theme.metrics.border_width,
        }
    }
}

/// Radius and border of a frame.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct Shape {
    /// Corner radius step.
    pub radius: Radius,
    /// Border kind.
    pub border: Border,
}

impl Shape {
    /// A shape from its two parts.
    pub fn new(radius: Radius, border: Border) -> Self {
        Self { radius, border }
    }

    /// Sets rounding and border width on `el`. The border color is the caller's.
    pub fn apply<E: Styled>(self, el: E, theme: &Theme) -> E {
        el.rounded(px(self.radius.px(theme)))
            .border(px(self.border.width(theme)))
    }
}

#[cfg(test)]
mod tests {
    use gpui::div;

    use super::*;

    #[test]
    fn radius_reads_metrics() {
        let t = Theme::light();
        assert_eq!(Radius::None.px(&t), 0.0);
        assert_eq!(Radius::Lg.px(&t), t.metrics.radius_lg);
        assert_eq!(Radius::Full.px(&t), t.metrics.radius_full);
    }

    #[test]
    fn apply_sets_radius_and_border() {
        let t = Theme::light();
        let mut el = Shape::new(Radius::Sm, Border::Hairline).apply(div(), &t);
        let s = el.style();
        assert_eq!(s.border_widths.top, Some(px(t.metrics.border_width).into()));
        assert_eq!(s.corner_radii.top_left, Some(px(t.metrics.radius_sm).into()));
    }
}
