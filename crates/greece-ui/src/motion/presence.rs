//! [`Presence`]: keeps an element mounted while it fades out.
//!
//! Single responsibility: the mounted/opacity lifecycle of an element whose
//! owner has stopped wanting it. The fade curve itself stays in
//! [`Exit`](super::Exit); this type owns the "stay mounted" part.
//!
//! ```ignore
//! presence.set_present(menu_open);
//! presence.advance(dt, &settings);
//! if presence.mounted() { menu.opacity(presence.opacity()) }
//! ```

use std::time::Duration;

use gpui::Window;

use super::ramp::Ramp;
use super::{MotionSettings, request_frame_if_needed};

/// Where an element is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresencePhase {
    /// Fading in.
    Entering,
    /// Fully shown.
    Present,
    /// Owner is gone; still fading out.
    Exiting,
    /// Fully hidden; do not draw.
    Gone,
}

/// Mount lifecycle with fade. Caller-owned state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presence {
    ramp: Ramp,
}

impl Presence {
    /// Creates a presence with the given initial state and durations
    /// (normally `theme.metrics.motion.enter_ms` and `exit_ms`).
    pub fn new(present: bool, enter_ms: u32, exit_ms: u32) -> Self {
        Self {
            ramp: Ramp::new(
                present,
                Duration::from_millis(enter_ms.into()),
                Duration::from_millis(exit_ms.into()),
            ),
        }
    }

    /// Tells the presence whether its owner still draws the element.
    pub fn set_present(&mut self, present: bool) {
        self.ramp.set_on(present);
    }

    /// Moves time forward by `dt` seconds.
    pub fn advance(&mut self, dt: f32, settings: &MotionSettings) {
        self.ramp.advance(dt, settings);
    }

    /// Requests another frame while the fade is moving.
    pub fn request_frame(&self, window: &Window) {
        request_frame_if_needed(window, !self.ramp.resting());
    }

    /// True while the element must still be drawn.
    pub fn mounted(&self) -> bool {
        self.phase() != PresencePhase::Gone
    }

    /// Opacity to draw with, 0 to 1.
    pub fn opacity(&self) -> f32 {
        self.ramp.eased()
    }

    /// The current phase.
    pub fn phase(&self) -> PresencePhase {
        match (self.ramp.is_on(), self.ramp.resting()) {
            (true, true) => PresencePhase::Present,
            (true, false) => PresencePhase::Entering,
            (false, false) => PresencePhase::Exiting,
            (false, true) => PresencePhase::Gone,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::ReduceMotion;

    #[test]
    fn stays_mounted_until_the_exit_finishes() {
        let s = MotionSettings::default();
        let mut p = Presence::new(false, 100, 200);
        assert_eq!(p.phase(), PresencePhase::Gone);
        assert!(!p.mounted());
        p.set_present(true);
        p.advance(0.05, &s);
        assert_eq!(p.phase(), PresencePhase::Entering);
        p.advance(1.0, &s);
        assert_eq!(p.phase(), PresencePhase::Present);
        p.set_present(false);
        p.advance(0.1, &s);
        assert_eq!(p.phase(), PresencePhase::Exiting);
        assert!(p.mounted() && p.opacity() > 0.0 && p.opacity() < 1.0);
        p.advance(0.2, &s);
        assert!(!p.mounted());
    }

    #[test]
    fn reduced_motion_unmounts_at_once() {
        let s = MotionSettings::new(Default::default(), ReduceMotion::Reduce);
        let mut p = Presence::new(true, 100, 200);
        p.set_present(false);
        p.advance(0.0, &s);
        assert!(!p.mounted());
    }
}
