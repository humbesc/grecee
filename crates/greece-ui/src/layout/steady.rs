//! A width that ignores sub-pixel moves.

/// Holds a measured length and only moves when the new value differs by at
/// least `epsilon`. Shells use it so a fractional resize does not re-classify
/// the width and restart layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steady {
    value: f32,
    epsilon: f32,
}

/// Smallest move, in logical pixels, that [`Steady`] follows by default.
const DEFAULT_EPSILON: f32 = 0.5;

impl Default for Steady {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl Steady {
    /// Creates a steady value starting at `value`.
    pub const fn new(value: f32) -> Self {
        Self {
            value,
            epsilon: DEFAULT_EPSILON,
        }
    }

    /// Sets the smallest move that is followed.
    pub const fn epsilon(mut self, epsilon: f32) -> Self {
        self.epsilon = epsilon;
        self
    }

    /// The current steady value.
    pub const fn get(&self) -> f32 {
        self.value
    }

    /// Feeds a new measurement. Returns `true` when the steady value moved.
    pub fn set(&mut self, next: f32) -> bool {
        if next.is_finite() && (next - self.value).abs() >= self.epsilon {
            self.value = next;
            true
        } else {
            false
        }
    }
}
