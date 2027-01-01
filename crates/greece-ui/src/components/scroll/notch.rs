//! One wheel notch scrolls a fixed number of lines on every platform.
//!
//! Responsibility: convert a wheel event into a pixel distance, so the same
//! physical notch moves the same amount everywhere. Only line-based wheel
//! events are normalised. Trackpad pixel and page deltas pass through
//! untouched.
//!
//! ```ignore
//! ScrollArea::new("log").wheel_notch(WheelNotch::lines(4.0));
//! ```

use gpui::{Pixels, Point, ScrollDelta, px};

/// Lines moved by one notch when the caller does not choose.
const DEFAULT_LINES: f32 = 3.0;

/// A fixed wheel step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelNotch {
    lines: f32,
}

impl Default for WheelNotch {
    fn default() -> Self {
        Self::lines(DEFAULT_LINES)
    }
}

impl WheelNotch {
    /// A notch that scrolls `lines` text lines.
    pub fn lines(lines: f32) -> Self {
        Self {
            lines: lines.max(0.0),
        }
    }

    /// Lines moved by one notch.
    pub fn line_count(&self) -> f32 {
        self.lines
    }

    /// The pixel distance of a wheel event, or `None` when the event is not
    /// a line-based wheel and must keep its own distance. Each event is one
    /// notch per axis: platforms report 1, 3 or 120 units for the same notch,
    /// so only the sign is used. The sign follows the event, so natural
    /// scrolling keeps working.
    pub fn distance(&self, delta: &ScrollDelta, line_height: Pixels) -> Option<Point<Pixels>> {
        let ScrollDelta::Lines(lines) = delta else {
            return None;
        };
        let step = |axis: f32| {
            if axis == 0.0 {
                px(0.0)
            } else {
                line_height * (self.lines * axis.signum())
            }
        };
        Some(Point {
            x: step(lines.x),
            y: step(lines.y),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::point;

    #[test]
    fn every_line_event_is_one_notch() {
        let notch = WheelNotch::lines(3.0);
        for units in [1.0_f32, 3.0, 120.0] {
            let d = notch
                .distance(&ScrollDelta::Lines(point(0.0, -units)), px(10.0))
                .unwrap();
            assert_eq!(d.y, px(-30.0));
            assert_eq!(d.x, px(0.0));
        }
    }

    #[test]
    fn pixel_and_page_deltas_pass_through() {
        let notch = WheelNotch::default();
        assert!(
            notch
                .distance(&ScrollDelta::Pixels(point(px(0.0), px(5.0))), px(10.0))
                .is_none()
        );
        assert!(
            notch
                .distance(&ScrollDelta::Pages(point(0.0, 1.0)), px(10.0))
                .is_none()
        );
    }
}
