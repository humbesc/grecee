//! The width ladder shared by [`Room`](super::Room) and [`AppWidth`](super::AppWidth).
//!
//! Responsibility: declare one ordered six-step width class, once, so the two
//! public enums cannot drift apart.

/// Declares an ordered width class enum with the six steps of the ladder.
macro_rules! width_ladder {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            /// Narrower than a small phone or a collapsed panel.
            Tiny,
            /// Narrow width, typically a phone or a collapsed panel.
            Narrow,
            /// Regular width.
            Regular,
            /// Wide width.
            Wide,
            /// Spacious width.
            Spacious,
            /// Large desktop width.
            Grand,
        }

        impl $name {
            /// Number of steps in the ladder.
            pub const COUNT: usize = 6;

            /// Every step, from the narrowest to the widest.
            pub const ALL: [$name; 6] = [
                $name::Tiny,
                $name::Narrow,
                $name::Regular,
                $name::Wide,
                $name::Spacious,
                $name::Grand,
            ];

            /// Classifies `px` against `breakpoints`.
            ///
            /// The result is monotonic in `px` for any breakpoint values:
            /// increasing the width can never move to a smaller step.
            pub fn from_width(px: f32, breakpoints: &$crate::layout::Breakpoints) -> Self {
                if px < breakpoints.narrow {
                    $name::Tiny
                } else if px < breakpoints.regular {
                    $name::Narrow
                } else if px < breakpoints.wide {
                    $name::Regular
                } else if px < breakpoints.spacious {
                    $name::Wide
                } else if px < breakpoints.grand {
                    $name::Spacious
                } else {
                    $name::Grand
                }
            }

            /// Whether this step is `Narrow` or smaller.
            pub fn is_compact(self) -> bool {
                self <= $name::Narrow
            }

            /// Whether this step is at least `other`.
            pub fn at_least(self, other: Self) -> bool {
                self >= other
            }

            /// Folds the two extra steps into the four classic ones.
            ///
            /// `Tiny` acts as `Narrow` and `Grand` as `Spacious`. Existing
            /// shell logic matches on this value, so screens do not change
            /// until an application opts into the new steps.
            pub fn classic(self) -> Self {
                match self {
                    $name::Tiny => $name::Narrow,
                    $name::Grand => $name::Spacious,
                    other => other,
                }
            }
        }
    };
}

pub(crate) use width_ladder;
