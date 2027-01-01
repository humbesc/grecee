//! [`Cascade`]: rows that surface one after another with a small stagger.
//!
//! Single responsibility: per-row progress of a staggered list entrance.

use gpui::Window;

use super::{MotionSettings, ease_out_cubic, request_frame_if_needed};

/// Delay between two neighbouring rows, in seconds.
const STAGGER: f32 = 0.04;
/// Time one row takes to surface, in seconds.
const ROW_DURATION: f32 = 0.18;
/// The whole cascade never runs longer than this, however many rows.
const MAX_TOTAL: f32 = 0.6;
/// Rows start this many logical pixels low and rise to rest.
const RISE: f32 = 8.0;

/// Staggered entrance of `count` rows. Caller-owned state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cascade {
    count: usize,
    elapsed: f32,
}

impl Cascade {
    /// Creates a cascade of `count` rows, not yet started (all rows hidden).
    pub fn new(count: usize) -> Self {
        Self {
            count,
            elapsed: 0.0,
        }
    }

    /// Restarts from hidden, for example when the list content changes.
    pub fn restart(&mut self, count: usize) {
        *self = Self::new(count);
    }

    /// Delay between rows: [`STAGGER`], shortened so the total stays under [`MAX_TOTAL`].
    fn stagger(&self) -> f32 {
        let gaps = self.count.saturating_sub(1).max(1) as f32;
        STAGGER.min((MAX_TOTAL - ROW_DURATION).max(0.0) / gaps)
    }

    fn total(&self) -> f32 {
        self.stagger() * self.count.saturating_sub(1) as f32 + ROW_DURATION
    }

    /// Moves time forward by `dt` seconds. Reduced motion shows every row.
    pub fn advance(&mut self, dt: f32, settings: &MotionSettings) {
        if settings.reduce_motion.is_active() {
            self.elapsed = self.total();
        } else if dt.is_finite() && dt > 0.0 {
            self.elapsed = (self.elapsed + dt * settings.pace.speed()).min(self.total());
        }
    }

    /// True when every row is shown.
    pub fn resting(&self) -> bool {
        self.elapsed >= self.total()
    }

    /// Requests another frame while rows are still surfacing.
    pub fn request_frame(&self, window: &Window) {
        request_frame_if_needed(window, !self.resting());
    }

    /// Eased progress of row `index`, 0 to 1. Rows past the end read as 1.
    pub fn progress(&self, index: usize) -> f32 {
        let start = self.stagger() * index as f32;
        ease_out_cubic((self.elapsed - start) / ROW_DURATION)
    }

    /// Opacity of row `index`.
    pub fn opacity(&self, index: usize) -> f32 {
        self.progress(index)
    }

    /// Downward offset of row `index` in logical pixels; 0 when settled.
    pub fn offset(&self, index: usize) -> f32 {
        RISE * (1.0 - self.progress(index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::ReduceMotion;

    #[test]
    fn rows_surface_in_order_and_finish() {
        let s = MotionSettings::default();
        let mut c = Cascade::new(5);
        assert_eq!(c.progress(0), 0.0);
        c.advance(0.1, &s);
        assert!(c.progress(0) > c.progress(1));
        assert!(c.progress(1) > c.progress(4));
        c.advance(5.0, &s);
        assert!(c.resting());
        assert!((0..5).all(|i| c.progress(i) == 1.0 && c.offset(i) == 0.0));
    }

    #[test]
    fn long_lists_stay_under_the_cap_and_reduced_motion_shows_all() {
        let mut c = Cascade::new(500);
        assert!(c.total() <= MAX_TOTAL + 1e-4);
        let s = MotionSettings::new(Default::default(), ReduceMotion::Reduce);
        c.advance(0.0, &s);
        assert!(c.resting() && c.progress(499) == 1.0);
        assert!(Cascade::new(0).total() > 0.0);
    }
}
