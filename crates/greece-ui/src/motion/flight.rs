//! [`Flight`]: an element that layout moves or resizes glides from its last
//! rectangle instead of jumping.
//!
//! Single responsibility: four springs (x, y, width, height) that chase the
//! rectangle layout assigned. The caller feeds the springs' [`Flight::rect`]
//! into layout (left/top/width/height), as [`Smooth`](super::Smooth) does.

use gpui::Window;

use super::{MotionSettings, Sprung, request_frame_if_needed};

/// A rectangle in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlightRect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl FlightRect {
    /// Creates a rectangle.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Springs that carry an element to its new rectangle. Caller-owned state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    x: Sprung,
    y: Sprung,
    width: Sprung,
    height: Sprung,
}

impl Flight {
    /// Creates a flight resting at `rect`.
    pub fn new(rect: FlightRect) -> Self {
        let at = |v: f32| Sprung::new(v, v);
        Self {
            x: at(rect.x),
            y: at(rect.y),
            width: at(rect.width),
            height: at(rect.height),
        }
    }

    /// Sends the element to `rect` from wherever it is now, keeping velocity.
    pub fn fly_to(&mut self, rect: FlightRect) {
        self.x.set_target(rect.x);
        self.y.set_target(rect.y);
        self.width.set_target(rect.width);
        self.height.set_target(rect.height);
    }

    /// The rectangle layout assigned most recently.
    pub fn target(&self) -> FlightRect {
        FlightRect::new(
            self.x.target,
            self.y.target,
            self.width.target,
            self.height.target,
        )
    }

    /// The rectangle to draw now.
    pub fn rect(&self) -> FlightRect {
        FlightRect::new(
            self.x.value,
            self.y.value,
            self.width.value,
            self.height.value,
        )
    }

    /// Moves time forward by `dt` seconds. Reduced motion lands at once.
    pub fn advance(&mut self, dt: f32, settings: &MotionSettings) {
        for spring in [&mut self.x, &mut self.y, &mut self.width, &mut self.height] {
            spring.follow_with(dt, settings.pace, settings.reduce_motion);
        }
    }

    /// True when every spring has settled.
    pub fn resting(&self) -> bool {
        [&self.x, &self.y, &self.width, &self.height]
            .into_iter()
            .all(|s| s.resting())
    }

    /// Requests another frame while the element is moving.
    pub fn request_frame(&self, window: &Window) {
        request_frame_if_needed(window, !self.resting());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::ReduceMotion;

    #[test]
    fn glides_to_the_new_rect_and_settles() {
        let s = MotionSettings::default();
        let to = FlightRect::new(100.0, 50.0, 200.0, 80.0);
        let mut f = Flight::new(FlightRect::new(0.0, 0.0, 100.0, 40.0));
        f.fly_to(to);
        assert_eq!(f.target(), to);
        f.advance(1.0 / 60.0, &s);
        let mid = f.rect();
        assert!(mid.x > 0.0 && mid.x < 100.0 && !f.resting());
        for _ in 0..600 {
            f.advance(1.0 / 60.0, &s);
        }
        assert!(f.resting());
        assert_eq!(f.rect(), to);
    }

    #[test]
    fn reduced_motion_jumps() {
        let s = MotionSettings::new(Default::default(), ReduceMotion::Reduce);
        let to = FlightRect::new(9.0, 9.0, 9.0, 9.0);
        let mut f = Flight::new(FlightRect::default());
        f.fly_to(to);
        f.advance(0.0, &s);
        assert_eq!(f.rect(), to);
    }
}
