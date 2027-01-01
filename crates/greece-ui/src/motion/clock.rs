//! [`FrameClock`]: turns frame timestamps into the `dt` the motion types take.

use std::time::Instant;

/// Longest step reported, in seconds. A stalled window must not teleport animations.
const MAX_STEP: f32 = 0.1;

/// Measures seconds between calls. Caller-owned state.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameClock {
    last: Option<Instant>,
}

impl FrameClock {
    /// Creates a clock whose first [`FrameClock::tick`] returns 0.
    pub fn new() -> Self {
        Self::default()
    }

    /// Seconds since the previous tick, capped at 0.1.
    pub fn tick(&mut self, now: Instant) -> f32 {
        let dt = self
            .last
            .map_or(0.0, |last| now.saturating_duration_since(last).as_secs_f32());
        self.last = Some(now);
        dt.min(MAX_STEP)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn first_tick_is_zero_and_long_gaps_are_capped() {
        let t0 = Instant::now();
        let mut c = FrameClock::new();
        assert_eq!(c.tick(t0), 0.0);
        assert!((c.tick(t0 + Duration::from_millis(16)) - 0.016).abs() < 1e-4);
        assert_eq!(c.tick(t0 + Duration::from_secs(10)), MAX_STEP);
    }
}
