//! Minimum widths of the six-step ladder.

/// Minimum widths for each [`Room`](super::Room) and [`AppWidth`](super::AppWidth).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breakpoints {
    /// Minimum width for `Tiny`. Always classified, kept for symmetry.
    pub tiny: f32,
    /// Minimum width for `Narrow`.
    pub narrow: f32,
    /// Minimum width for `Regular`.
    pub regular: f32,
    /// Minimum width for `Wide`.
    pub wide: f32,
    /// Minimum width for `Spacious`.
    pub spacious: f32,
    /// Minimum width for `Grand`.
    pub grand: f32,
}

impl Default for Breakpoints {
    fn default() -> Self {
        Self::new(0.0, 360.0, 480.0, 720.0, 1100.0, 1440.0)
    }
}

impl Breakpoints {
    /// Creates breakpoints from the six minimum widths.
    pub const fn new(
        tiny: f32,
        narrow: f32,
        regular: f32,
        wide: f32,
        spacious: f32,
        grand: f32,
    ) -> Self {
        Self {
            tiny,
            narrow,
            regular,
            wide,
            spacious,
            grand,
        }
    }

    /// Creates breakpoints from the four classic minimum widths.
    ///
    /// `Tiny` starts at 0 and `Grand` is never reached.
    #[deprecated(note = "use `Breakpoints::new` with six minimum widths")]
    pub const fn from_four(narrow: f32, regular: f32, wide: f32, spacious: f32) -> Self {
        Self::new(0.0, narrow, regular, wide, spacious, f32::INFINITY)
    }
}
