//! Responsive width classification.
//!
//! A [`Room`] is a named width class computed from the content area, not the
//! raw viewport. Shells publish the current room through
//! [`crate::LayoutContext`] so screens and panels can adapt without reading
//! pixel widths.
//!
//! [`AppWidth`] uses the same breakpoints for the full application viewport.
//! Shell chrome such as side panels and nav bars follows `AppWidth`, while
//! screen content continues to follow `Room`. This keeps a panel resize from
//! changing the width class that controls the panel itself.

/// Width class for the current content area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Room {
    /// Narrow content, typically a phone or a collapsed panel.
    Narrow,
    /// Regular content width.
    Regular,
    /// Wide content width.
    Wide,
    /// Spacious content width.
    Spacious,
}

/// Width class for the full application viewport.
///
/// Unlike [`Room`], this value does not change when shell panels consume
/// content space. Shell layout decisions for Left/Right regions use
/// `AppWidth`; screen content uses `Room`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AppWidth {
    /// Narrow application window.
    Narrow,
    /// Regular application window.
    Regular,
    /// Wide application window.
    Wide,
    /// Spacious application window.
    Spacious,
}

/// Minimum content widths for each [`Room`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breakpoints {
    /// Minimum width for [`Room::Narrow`].
    pub narrow: f32,
    /// Minimum width for [`Room::Regular`].
    pub regular: f32,
    /// Minimum width for [`Room::Wide`].
    pub wide: f32,
    /// Minimum width for [`Room::Spacious`].
    pub spacious: f32,
}

impl Default for Breakpoints {
    fn default() -> Self {
        Self {
            narrow: 0.0,
            regular: 480.0,
            wide: 720.0,
            spacious: 1100.0,
        }
    }
}

impl Breakpoints {
    /// Creates breakpoints from the four minimum widths.
    pub const fn new(narrow: f32, regular: f32, wide: f32, spacious: f32) -> Self {
        Self {
            narrow,
            regular,
            wide,
            spacious,
        }
    }
}

impl Room {
    /// Classifies `px` against `breakpoints`.
    ///
    /// The result is monotonic in `px` for any breakpoint values: increasing
    /// the width can never move to a smaller room.
    pub fn from_width(px: f32, breakpoints: &Breakpoints) -> Self {
        if px < breakpoints.narrow || px < breakpoints.regular {
            Room::Narrow
        } else if px < breakpoints.wide {
            Room::Regular
        } else if px < breakpoints.spacious {
            Room::Wide
        } else {
            Room::Spacious
        }
    }
}

impl AppWidth {
    /// Classifies a full-window `px` width against `breakpoints`.
    pub fn from_width(px: f32, breakpoints: &Breakpoints) -> Self {
        if px < breakpoints.narrow || px < breakpoints.regular {
            AppWidth::Narrow
        } else if px < breakpoints.wide {
            AppWidth::Regular
        } else if px < breakpoints.spacious {
            AppWidth::Wide
        } else {
            AppWidth::Spacious
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn default_breakpoints() -> Breakpoints {
        Breakpoints::default()
    }

    #[test]
    fn breakpoints_have_framework_defaults() {
        let breakpoints = Breakpoints::default();
        assert_eq!(breakpoints.narrow, 0.0);
        assert_eq!(breakpoints.regular, 480.0);
        assert_eq!(breakpoints.wide, 720.0);
        assert_eq!(breakpoints.spacious, 1100.0);
    }

    #[test]
    fn from_width_classifies_default_boundaries() {
        let bp = default_breakpoints();

        assert_eq!(Room::from_width(0.0, &bp), Room::Narrow);
        assert_eq!(Room::from_width(479.9, &bp), Room::Narrow);
        assert_eq!(Room::from_width(480.0, &bp), Room::Regular);
        assert_eq!(Room::from_width(719.9, &bp), Room::Regular);
        assert_eq!(Room::from_width(720.0, &bp), Room::Wide);
        assert_eq!(Room::from_width(1099.9, &bp), Room::Wide);
        assert_eq!(Room::from_width(1100.0, &bp), Room::Spacious);
        assert_eq!(Room::from_width(4000.0, &bp), Room::Spacious);
    }

    #[test]
    fn app_width_uses_viewport_boundaries() {
        let bp = default_breakpoints();

        assert_eq!(AppWidth::from_width(0.0, &bp), AppWidth::Narrow);
        assert_eq!(AppWidth::from_width(479.9, &bp), AppWidth::Narrow);
        assert_eq!(AppWidth::from_width(480.0, &bp), AppWidth::Regular);
        assert_eq!(AppWidth::from_width(719.9, &bp), AppWidth::Regular);
        assert_eq!(AppWidth::from_width(720.0, &bp), AppWidth::Wide);
        assert_eq!(AppWidth::from_width(1099.9, &bp), AppWidth::Wide);
        assert_eq!(AppWidth::from_width(1100.0, &bp), AppWidth::Spacious);
        assert_eq!(AppWidth::from_width(4000.0, &bp), AppWidth::Spacious);
    }

    #[test]
    fn from_width_uses_custom_breakpoints() {
        let bp = Breakpoints::new(10.0, 100.0, 200.0, 300.0);
        assert_eq!(Room::from_width(0.0, &bp), Room::Narrow);
        assert_eq!(Room::from_width(9.9, &bp), Room::Narrow);
        assert_eq!(Room::from_width(10.0, &bp), Room::Narrow);
        assert_eq!(Room::from_width(99.9, &bp), Room::Narrow);
        assert_eq!(Room::from_width(100.0, &bp), Room::Regular);
        assert_eq!(Room::from_width(199.9, &bp), Room::Regular);
        assert_eq!(Room::from_width(200.0, &bp), Room::Wide);
        assert_eq!(Room::from_width(299.9, &bp), Room::Wide);
        assert_eq!(Room::from_width(300.0, &bp), Room::Spacious);
    }

    #[test]
    fn rooms_are_ordered_from_narrow_to_spacious() {
        assert!(Room::Narrow < Room::Regular);
        assert!(Room::Regular < Room::Wide);
        assert!(Room::Wide < Room::Spacious);
    }

    /// Generates breakpoint configurations whose thresholds are ordered.
    fn ordered_breakpoints() -> impl Strategy<Value = Breakpoints> {
        (0.0f32..600.0, 0.0f32..600.0, 0.0f32..600.0).prop_map(
            |(narrow, regular_delta, wide_delta)| {
                let regular = narrow + regular_delta;
                let wide = regular + wide_delta;
                let spacious = wide + 1.0;
                Breakpoints::new(narrow, regular, wide, spacious)
            },
        )
    }

    // Feature: greece-framework, Property 2: Room monotonicity
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(128))]

        #[test]
        fn room_monotonicity(
            w1 in -1000.0f32..5000.0,
            w2 in -1000.0f32..5000.0,
            breakpoints in ordered_breakpoints(),
        ) {
            prop_assume!(w1 < w2);
            prop_assert!(
                Room::from_width(w1, &breakpoints) <= Room::from_width(w2, &breakpoints),
                "room decreased from width {} to {} with {:?}",
                w1,
                w2,
                breakpoints
            );
        }
    }
}
