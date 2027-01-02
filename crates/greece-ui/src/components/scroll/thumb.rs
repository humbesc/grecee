//! Pure scrollbar geometry: thumb size and position, drag and paging maths.
//!
//! Responsibility: turn viewport, content and offset numbers into thumb
//! numbers and back. It knows nothing about GPUI, so it is unit tested.
//! All values are in logical pixels along one axis. `scrolled` is the
//! distance scrolled from the start, always in `0.0..=max`.

use gpui::{Axis, Bounds, point, px, size};

use crate::blocks::behavior::DragValue;

/// Smallest thumb length, so a huge document keeps a grabbable thumb.
/// A non-scaling floor, not a design size.
const MIN_THUMB_LEN: f32 = 24.0;

/// Where the thumb sits on its track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Thumb {
    /// Distance from the track start.
    pub start: f32,
    /// Thumb length.
    pub len: f32,
}

impl Thumb {
    /// Computes the thumb, or `None` when nothing can scroll.
    pub(crate) fn new(viewport: f32, max: f32, scrolled: f32, track: f32) -> Option<Self> {
        if max <= 0.5 || viewport <= 0.0 || track <= 0.0 {
            return None;
        }
        let content = viewport + max;
        let len = (track * viewport / content)
            .max(MIN_THUMB_LEN.min(track))
            .min(track);
        let start = (track - len) * (scrolled / max).clamp(0.0, 1.0);
        Some(Self { start, len })
    }

    /// Where a press at `pos` on the track lands: `-1` before the thumb,
    /// `1` after it, `0` on it.
    pub(crate) fn side(&self, pos: f32) -> i8 {
        if pos < self.start {
            -1
        } else if pos > self.start + self.len {
            1
        } else {
            0
        }
    }
}

/// Where a thumb drag lands, given where the drag began.
///
/// The thumb travels `track - thumb.len` for the whole scroll range, so the
/// drag is a [`DragValue`] over a track that starts where the pointer would
/// sit with the thumb at offset 0. The pointer started at `0.0`.
pub(crate) fn drag_target(
    thumb: &Thumb,
    start_scrolled: f32,
    pointer_delta: f32,
    max: f32,
    track: f32,
) -> f32 {
    let room = track - thumb.len;
    if room <= 0.0 || max <= 0.0 {
        return start_scrolled;
    }
    let origin = -start_scrolled / max * room;
    let lane = Bounds::new(point(px(origin), px(0.0)), size(px(room), px(1.0)));
    DragValue { axis: Axis::Horizontal, min: 0.0, max, step: None, invert: false }
        .value_at(point(px(pointer_delta), px(0.0)), lane)
}

/// A keyboard command on a scroll region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScrollKey {
    LineBack,
    LineForward,
    PageBack,
    PageForward,
    Start,
    End,
}

impl ScrollKey {
    /// Maps a GPUI key name on the vertical axis.
    pub(crate) fn vertical(key: &str) -> Option<Self> {
        Some(match key {
            "up" => Self::LineBack,
            "down" => Self::LineForward,
            "pageup" => Self::PageBack,
            "pagedown" | "space" => Self::PageForward,
            "home" => Self::Start,
            "end" => Self::End,
            _ => return None,
        })
    }

    /// Maps a GPUI key name on the horizontal axis.
    pub(crate) fn horizontal(key: &str) -> Option<Self> {
        Some(match key {
            "left" => Self::LineBack,
            "right" => Self::LineForward,
            "home" => Self::Start,
            "end" => Self::End,
            _ => return None,
        })
    }

    /// The scrolled distance after this command, clamped to `0.0..=max`.
    pub(crate) fn target(self, scrolled: f32, viewport: f32, max: f32, line: f32) -> f32 {
        let page = viewport * PAGE_SHARE;
        match self {
            Self::LineBack => scrolled - line,
            Self::LineForward => scrolled + line,
            Self::PageBack => scrolled - page,
            Self::PageForward => scrolled + page,
            Self::Start => 0.0,
            Self::End => max,
        }
        .clamp(0.0, max)
    }
}

pub(crate) use crate::blocks::behavior::PAGE_SHARE;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_thumb_when_content_fits() {
        assert_eq!(Thumb::new(100.0, 0.0, 0.0, 100.0), None);
    }

    #[test]
    fn thumb_length_follows_the_viewport_share() {
        let thumb = Thumb::new(100.0, 300.0, 0.0, 100.0).unwrap();
        assert!((thumb.len - 25.0).abs() < 1e-3);
        assert_eq!(thumb.start, 0.0);
    }

    #[test]
    fn thumb_keeps_a_minimum_length() {
        let thumb = Thumb::new(100.0, 1_000_000.0, 0.0, 100.0).unwrap();
        assert_eq!(thumb.len, MIN_THUMB_LEN);
    }

    #[test]
    fn thumb_reaches_the_track_end_at_max() {
        let thumb = Thumb::new(100.0, 300.0, 300.0, 100.0).unwrap();
        assert!((thumb.start + thumb.len - 100.0).abs() < 1e-3);
    }

    #[test]
    fn drag_is_clamped() {
        let thumb = Thumb::new(100.0, 300.0, 0.0, 100.0).unwrap();
        assert_eq!(drag_target(&thumb, 0.0, 10_000.0, 300.0, 100.0), 300.0);
        assert_eq!(drag_target(&thumb, 0.0, -10_000.0, 300.0, 100.0), 0.0);
    }

    #[test]
    fn drag_moves_the_offset_in_proportion() {
        // room 75, max 300: 1px of pointer travel is 4px of scroll.
        let thumb = Thumb::new(100.0, 300.0, 0.0, 100.0).unwrap();
        assert!((drag_target(&thumb, 0.0, 10.0, 300.0, 100.0) - 40.0).abs() < 1e-3);
        assert!((drag_target(&thumb, 100.0, -5.0, 300.0, 100.0) - 80.0).abs() < 1e-3);
        assert_eq!(drag_target(&thumb, 120.0, 0.0, 300.0, 100.0), 120.0);
    }

    #[test]
    fn track_press_reports_a_side() {
        let thumb = Thumb::new(100.0, 300.0, 150.0, 100.0).unwrap();
        assert_eq!(thumb.side(0.0), -1);
        assert_eq!(thumb.side(thumb.start + 1.0), 0);
        assert_eq!(thumb.side(99.0), 1);
    }

    #[test]
    fn keys_map_and_clamp() {
        assert_eq!(
            ScrollKey::vertical("pagedown"),
            Some(ScrollKey::PageForward)
        );
        assert_eq!(ScrollKey::vertical("left"), None);
        assert_eq!(ScrollKey::horizontal("left"), Some(ScrollKey::LineBack));
        assert_eq!(ScrollKey::LineBack.target(5.0, 100.0, 300.0, 20.0), 0.0);
        assert_eq!(ScrollKey::PageForward.target(0.0, 100.0, 300.0, 20.0), 90.0);
        assert_eq!(ScrollKey::End.target(0.0, 100.0, 300.0, 20.0), 300.0);
        assert_eq!(ScrollKey::Start.target(200.0, 100.0, 300.0, 20.0), 0.0);
    }
}
