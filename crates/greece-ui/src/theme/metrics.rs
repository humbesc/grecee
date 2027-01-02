//! Metrics: spacing, radii, sizes and typography, produced at one scale.
//!
//! Responsibility: turn the user's scale, rounding and row-size choices into
//! concrete pixel values. Colors live in [`super::tokens`].

use gpui::{Pixels, px};

/// User-selectable corner rounding. Sets `radius_sm`, `radius_md` and `radius_lg`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Rounding {
    /// Sharp corners.
    Square,
    /// Barely rounded corners.
    Subtle,
    /// The framework default.
    #[default]
    Rounded,
    /// Strongly rounded corners.
    Round,
}

impl Rounding {
    /// Small, medium and large radii at scale 1.0.
    const fn radii(self) -> (f32, f32, f32) {
        match self {
            Rounding::Square => (0.0, 0.0, 0.0),
            Rounding::Subtle => (2.0, 4.0, 6.0),
            Rounding::Rounded => (4.0, 8.0, 12.0),
            Rounding::Round => (8.0, 12.0, 18.0),
        }
    }
}

/// User-selectable row density for tables and lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RowSize {
    /// Dense rows.
    Compact,
    /// The framework default.
    #[default]
    Regular,
    /// Airy rows.
    Spacious,
}

impl RowSize {
    const fn factor(self) -> f32 {
        match self {
            RowSize::Compact => 0.85,
            RowSize::Regular => 1.0,
            RowSize::Spacious => 1.2,
        }
    }
}

/// Animation durations in milliseconds, before the user's motion setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionDurations {
    /// Hover fill fade.
    ///
    /// Deprecated: read `theme.motion` (`MotionTheme`) instead. Kept for one release.
    pub hover_ms: u32,
    /// Press scale.
    ///
    /// Deprecated: read `theme.motion` (`MotionTheme`) instead. Kept for one release.
    pub press_ms: u32,
    /// Entrance of a view or surface.
    ///
    /// Deprecated: read `theme.motion` (`MotionTheme`) instead. Kept for one release.
    pub enter_ms: u32,
    /// Exit of a view or surface.
    ///
    /// Deprecated: read `theme.motion` (`MotionTheme`) instead. Kept for one release.
    pub exit_ms: u32,
    /// Delay before a tooltip shows.
    pub tooltip_delay_ms: u32,
    /// Delay before hovering a menu row opens its submenu, so a pointer
    /// passing over the row does not flash it. Also the grace time before a
    /// hover-opened submenu closes once neither it nor its row is hovered.
    pub submenu_delay_ms: u32,
}

impl Default for MotionDurations {
    fn default() -> Self {
        Self {
            hover_ms: 120,
            press_ms: 90,
            enter_ms: 180,
            exit_ms: 140,
            tooltip_delay_ms: 500,
            submenu_delay_ms: 50,
        }
    }
}

/// Smallest and largest interface scale.
pub const MIN_SCALE: f32 = 0.5;
/// Largest interface scale.
pub const MAX_SCALE: f32 = 2.0;

/// Spacing, radii, row heights, and typography scales.
#[derive(Clone, Debug, PartialEq)]
pub struct Metrics {
    /// Interface scale, 0.5 to 2.0. Every size below is produced at this scale.
    pub scale: f32,
    /// Corner rounding in effect.
    pub rounding: Rounding,
    /// Row density in effect.
    pub row_size: RowSize,
    pub spacing_0: f32,
    pub spacing_1: f32,
    pub spacing_2: f32,
    pub spacing_3: f32,
    pub spacing_4: f32,
    pub spacing_5: f32,
    pub spacing_6: f32,
    pub radius_sm: f32,
    pub radius_md: f32,
    pub radius_lg: f32,
    pub radius_full: f32,
    pub border_width: f32,
    pub row_height_sm: f32,
    pub row_height_md: f32,
    pub row_height_lg: f32,
    pub control_height_sm: f32,
    pub control_height_md: f32,
    /// Large control height.
    pub control_height_lg: f32,
    pub font_size_xs: f32,
    pub font_size_sm: f32,
    pub font_size_md: f32,
    pub font_size_lg: f32,
    pub font_size_xl: f32,
    pub font_size_title: f32,
    /// Small icon size.
    pub icon_size_sm: f32,
    /// Medium icon size.
    pub icon_size_md: f32,
    /// Large icon size.
    pub icon_size_lg: f32,
    /// Visible width of a scrollbar thumb.
    pub scrollbar_width: f32,
    /// Pointer target width of a scrollbar.
    pub scrollbar_hit_width: f32,
    /// Thickness of the focus outline.
    pub focus_ring_width: f32,
    /// Smallest content column a layout may squeeze to.
    pub min_content_width: f32,
    /// Animation durations.
    pub motion: MotionDurations,
}

impl Default for Metrics {
    fn default() -> Self {
        Self::build(1.0, Rounding::default(), RowSize::default())
    }
}

impl Metrics {
    fn build(scale: f32, rounding: Rounding, row_size: RowSize) -> Self {
        let scale = if scale.is_finite() {
            scale.clamp(MIN_SCALE, MAX_SCALE)
        } else {
            1.0
        };
        let s = |value: f32| value * scale;
        let row = |value: f32| (value * row_size.factor() * scale).round();
        let (sm, md, lg) = rounding.radii();
        Self {
            scale,
            rounding,
            row_size,
            spacing_0: 0.0,
            spacing_1: s(4.0),
            spacing_2: s(8.0),
            spacing_3: s(12.0),
            spacing_4: s(16.0),
            spacing_5: s(24.0),
            spacing_6: s(32.0),
            radius_sm: s(sm),
            radius_md: s(md),
            radius_lg: s(lg),
            radius_full: 9999.0,
            border_width: 1.0,
            row_height_sm: row(28.0),
            row_height_md: row(36.0),
            row_height_lg: row(44.0),
            control_height_sm: s(28.0),
            control_height_md: s(36.0),
            control_height_lg: s(44.0),
            font_size_xs: s(11.0),
            font_size_sm: s(12.0),
            font_size_md: s(14.0),
            font_size_lg: s(16.0),
            font_size_xl: s(20.0),
            font_size_title: s(28.0),
            icon_size_sm: s(14.0),
            icon_size_md: s(16.0),
            icon_size_lg: s(24.0),
            scrollbar_width: s(6.0),
            scrollbar_hit_width: s(14.0),
            focus_ring_width: 2.0,
            min_content_width: 240.0,
            motion: MotionDurations::default(),
        }
    }

    /// Returns these metrics at `scale` (clamped to 0.5 to 2.0), keeping the
    /// rounding and row size.
    pub fn with_scale(&self, scale: f32) -> Self {
        Self {
            motion: self.motion,
            ..Self::build(scale, self.rounding, self.row_size)
        }
    }

    /// Returns these metrics with corner `rounding`, keeping scale and row size.
    pub fn with_rounding(&self, rounding: Rounding) -> Self {
        Self {
            motion: self.motion,
            ..Self::build(self.scale, rounding, self.row_size)
        }
    }

    /// Returns these metrics with row density `row_size`, keeping scale and rounding.
    pub fn with_row_size(&self, row_size: RowSize) -> Self {
        Self {
            motion: self.motion,
            ..Self::build(self.scale, self.rounding, row_size)
        }
    }

    /// Returns a spacing step in logical pixels.
    pub fn spacing(&self, step: u8) -> f32 {
        match step {
            0 => self.spacing_0,
            1 => self.spacing_1,
            2 => self.spacing_2,
            3 => self.spacing_3,
            4 => self.spacing_4,
            5 => self.spacing_5,
            _ => self.spacing_6,
        }
    }

    /// Returns a spacing step as GPUI pixels.
    pub fn spacing_px(&self, step: u8) -> Pixels {
        px(self.spacing(step))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_scale_one_rounded_and_keeps_classic_values() {
        let m = Metrics::default();
        assert_eq!(
            (m.scale, m.rounding, m.row_size),
            (1.0, Rounding::Rounded, RowSize::Regular)
        );
        assert_eq!(
            (m.spacing_1, m.radius_md, m.row_height_md),
            (4.0, 8.0, 36.0)
        );
        assert_eq!((m.control_height_md, m.font_size_md), (36.0, 14.0));
    }

    #[test]
    fn scale_multiplies_sizes_and_clamps() {
        let m = Metrics::default().with_scale(2.0);
        assert_eq!(
            (m.spacing_2, m.radius_md, m.font_size_md),
            (16.0, 16.0, 28.0)
        );
        assert_eq!(Metrics::default().with_scale(9.0).scale, MAX_SCALE);
        assert_eq!(Metrics::default().with_scale(0.0).scale, MIN_SCALE);
        assert_eq!(m.with_scale(1.0), Metrics::default());
    }

    #[test]
    fn rounding_and_row_size_change_only_their_fields() {
        let square = Metrics::default().with_rounding(Rounding::Square);
        assert_eq!(
            (square.radius_sm, square.radius_md, square.radius_lg),
            (0.0, 0.0, 0.0)
        );
        assert_eq!(square.spacing_2, 8.0);
        let compact = Metrics::default().with_row_size(RowSize::Compact);
        assert!(compact.row_height_md < 36.0);
        assert_eq!(compact.radius_md, 8.0);
    }
}
