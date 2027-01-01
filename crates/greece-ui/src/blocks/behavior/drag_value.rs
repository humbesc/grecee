//! Behavior block `drag_value`: a pointer position on a track to a value.
//!
//! Pure math. Wiring to events (`attach`) comes with adoption.

use gpui::{Axis, Bounds, Pixels, Point};

/// Maps a pointer position on a track to a value in `min..=max`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragValue {
    pub axis: Axis,
    pub min: f32,
    pub max: f32,
    /// Snap size; `None` is continuous.
    pub step: Option<f32>,
    /// `true` when the value grows toward the track start.
    pub invert: bool,
}

impl DragValue {
    /// Where `pos` sits on `track`, from `0.0` to `1.0`. A flat track gives `0.0`.
    pub fn fraction_at(&self, pos: Point<Pixels>, track: Bounds<Pixels>) -> f32 {
        let (at, start, len) = match self.axis {
            Axis::Horizontal => (pos.x, track.left(), track.size.width),
            Axis::Vertical => (pos.y, track.top(), track.size.height),
        };
        let len = len.as_f32();
        if len <= 0.0 {
            return 0.0;
        }
        let f = ((at - start).as_f32() / len).clamp(0.0, 1.0);
        if self.invert { 1.0 - f } else { f }
    }

    /// The value at `pos`, snapped to `step` and kept in range.
    pub fn value_at(&self, pos: Point<Pixels>, track: Bounds<Pixels>) -> f32 {
        let (lo, hi) = if self.min <= self.max {
            (self.min, self.max)
        } else {
            (self.max, self.min)
        };
        let v = lo + (hi - lo) * self.fraction_at(pos, track);
        match self.step.filter(|s| *s > 0.0) {
            Some(s) => (lo + ((v - lo) / s).round() * s).clamp(lo, hi),
            None => v,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn track() -> Bounds<Pixels> {
        Bounds::new(point(px(100.0), px(50.0)), size(px(200.0), px(100.0)))
    }

    fn drag(axis: Axis, step: Option<f32>, invert: bool) -> DragValue {
        DragValue { axis, min: 0.0, max: 10.0, step, invert }
    }

    #[test]
    fn horizontal_maps_and_clamps() {
        let d = drag(Axis::Horizontal, None, false);
        assert_eq!(d.value_at(point(px(200.0), px(0.0)), track()), 5.0);
        assert_eq!(d.value_at(point(px(0.0), px(0.0)), track()), 0.0);
        assert_eq!(d.value_at(point(px(900.0), px(0.0)), track()), 10.0);
    }

    #[test]
    fn vertical_uses_height_and_invert_flips() {
        let d = drag(Axis::Vertical, None, true);
        assert_eq!(d.value_at(point(px(0.0), px(75.0)), track()), 7.5);
    }

    #[test]
    fn step_snaps() {
        let d = drag(Axis::Horizontal, Some(2.0), false);
        assert_eq!(d.value_at(point(px(170.0), px(0.0)), track()), 4.0);
    }

    #[test]
    fn flat_track_gives_min() {
        let d = drag(Axis::Horizontal, None, false);
        let flat = Bounds::new(point(px(0.0), px(0.0)), size(px(0.0), px(10.0)));
        assert_eq!(d.value_at(point(px(5.0), px(0.0)), flat), 0.0);
    }
}
