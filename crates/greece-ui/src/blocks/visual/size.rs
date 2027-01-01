//! Visual block `Size`: the three control sizes (D6, D19).
//!
//! Responsibility: map one size step to theme metrics (height, font, icon,
//! horizontal padding). Replaces `ButtonSize`; `Md` is the default and matches
//! the fixed `control_height_md` of TextInput, Dropdown, Slider and Tabs.

use crate::theme::Theme;

/// Height, type size, icon size and padding of a control.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum Size {
    /// Compact control.
    Sm,
    /// Regular control.
    #[default]
    Md,
    /// Large, touch-friendly control.
    Lg,
}

impl Size {
    /// Control height in logical pixels (`control_height_*`).
    pub fn height(self, theme: &Theme) -> f32 {
        let m = &theme.metrics;
        match self {
            Self::Sm => m.control_height_sm,
            Self::Md => m.control_height_md,
            Self::Lg => m.control_height_lg,
        }
    }

    /// Font size (`font_size_*`).
    pub fn font(self, theme: &Theme) -> f32 {
        let m = &theme.metrics;
        match self {
            Self::Sm => m.font_size_sm,
            Self::Md => m.font_size_md,
            Self::Lg => m.font_size_lg,
        }
    }

    /// Horizontal padding (`spacing_2`, `spacing_3`, `spacing_4`).
    pub fn pad_x(self, theme: &Theme) -> f32 {
        let m = &theme.metrics;
        match self {
            Self::Sm => m.spacing_2,
            Self::Md => m.spacing_3,
            Self::Lg => m.spacing_4,
        }
    }

    /// Icon size (`icon_size_*`).
    pub fn icon(self, theme: &Theme) -> f32 {
        let m = &theme.metrics;
        match self {
            Self::Sm => m.icon_size_sm,
            Self::Md => m.icon_size_md,
            Self::Lg => m.icon_size_lg,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md_is_default_and_matches_fixed_heights() {
        let theme = Theme::light();
        assert_eq!(Size::default(), Size::Md);
        assert_eq!(Size::Md.height(&theme), theme.metrics.control_height_md);
    }

    #[test]
    fn sizes_grow_in_every_dimension() {
        let t = Theme::light();
        for f in [Size::height, Size::font, Size::pad_x, Size::icon] {
            assert!(f(Size::Sm, &t) < f(Size::Md, &t));
            assert!(f(Size::Md, &t) < f(Size::Lg, &t));
        }
    }
}
