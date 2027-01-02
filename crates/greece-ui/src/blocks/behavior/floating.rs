//! Behavior block `floating`: anchor a surface to bounds or a point (design 4.2).

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Bounds, IntoElement, Pixels, Point, anchored, canvas, deferred, point, px};

use crate::theme::ThemeContextExt as _;

/// Measures the bounds of the element it is placed in (an absolute, full-size canvas).
/// Replaces the bounds-capture `canvas` written six times. Clones share the cell.
#[derive(Clone, Default)]
pub struct BoundsProbe(Rc<Cell<Bounds<Pixels>>>);

impl BoundsProbe {
    pub fn new() -> Self {
        Self::default()
    }

    /// The bounds seen in the last prepaint; empty before the first frame.
    pub fn get(&self) -> Bounds<Pixels> {
        self.0.get()
    }

    /// The shared cell, for `Dismiss::exclude`.
    pub fn cell(&self) -> Rc<Cell<Bounds<Pixels>>> {
        self.0.clone()
    }

    /// Add as a child of a `relative()` parent: the probe fills it.
    pub fn element(&self) -> impl IntoElement {
        let cell = self.0.clone();
        canvas(move |bounds, _, _| cell.set(bounds), |_, _, _, _| {})
            .absolute()
            .size_full()
    }
}

/// What the surface attaches to.
#[derive(Clone)]
pub enum Anchor {
    /// The measured bounds of a trigger.
    Bounds(BoundsProbe),
    /// A window point (a context menu opened at the pointer).
    Point(Point<Pixels>),
}

/// Where and how a surface floats.
#[derive(Clone)]
pub struct Floating {
    pub anchor: Anchor,
    pub placement: Placement,
    /// Space between trigger and surface.
    pub gap: Pixels,
    /// Minimum distance from the window edge.
    pub margin: Pixels,
}

impl Floating {
    /// Gap and margin from the theme spacing tokens (`spacing_1`, `spacing_2`).
    pub fn new(anchor: Anchor, placement: Placement, cx: &App) -> Self {
        let m = &cx.theme().metrics;
        Self { anchor, placement, gap: px(m.spacing_1), margin: px(m.spacing_2) }
    }

    /// `deferred(anchored()..snap_to_window_with_margin)` around `surface`.
    pub fn render(&self, surface: impl IntoElement) -> impl IntoElement {
        let (corner, anchor) = self.placement.corners();
        let el = match &self.anchor {
            Anchor::Bounds(probe) => {
                anchored().attach(probe.get(), corner).anchor(anchor)
            }
            Anchor::Point(at) => anchored().position(*at),
        };
        deferred(
            el.offset(self.placement.offset(self.gap))
                .snap_to_window_with_margin(self.margin)
                .child(surface),
        )
    }
}

/// Which side of the trigger the surface prefers, and how it lines up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Placement {
    /// Below the trigger, left edges aligned.
    #[default]
    BottomStart,
    /// Below the trigger, right edges aligned.
    BottomEnd,
    /// Above the trigger, left edges aligned.
    TopStart,
    /// Above the trigger, right edges aligned.
    TopEnd,
    /// Left of the trigger, tops aligned.
    Start,
    /// Right of the trigger, tops aligned.
    End,
}

impl Placement {
    /// The trigger corner the surface attaches to, and the surface corner that
    /// sits on it.
    pub fn corners(self) -> (gpui::Anchor, gpui::Anchor) {
        match self {
            Placement::BottomStart => (gpui::Anchor::BottomLeft, gpui::Anchor::TopLeft),
            Placement::BottomEnd => (gpui::Anchor::BottomRight, gpui::Anchor::TopRight),
            Placement::TopStart => (gpui::Anchor::TopLeft, gpui::Anchor::BottomLeft),
            Placement::TopEnd => (gpui::Anchor::TopRight, gpui::Anchor::BottomRight),
            Placement::Start => (gpui::Anchor::TopLeft, gpui::Anchor::TopRight),
            Placement::End => (gpui::Anchor::TopRight, gpui::Anchor::TopLeft),
        }
    }

    /// The gap to leave between trigger and surface, as an offset that points
    /// away from the trigger. GPUI flips it together with the placement.
    pub fn offset(self, gap: Pixels) -> Point<Pixels> {
        match self {
            Placement::BottomStart | Placement::BottomEnd => point(px(0.0), gap),
            Placement::TopStart | Placement::TopEnd => point(px(0.0), -gap),
            Placement::Start => point(-gap, px(0.0)),
            Placement::End => point(gap, px(0.0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    #[test]
    fn probe_clones_share_bounds() {
        let a = BoundsProbe::new();
        let b = a.clone();
        let bounds = Bounds::new(point(px(1.0), px(2.0)), size(px(3.0), px(4.0)));
        a.cell().set(bounds);
        assert_eq!(b.get(), bounds);
    }

    #[test]
    fn placements_attach_to_the_opposite_corner_of_the_surface() {
        let (corner, anchor) = Placement::BottomStart.corners();
        assert_eq!((corner, anchor), (gpui::Anchor::BottomLeft, gpui::Anchor::TopLeft));
        assert_eq!(
            Placement::End.corners(),
            (gpui::Anchor::TopRight, gpui::Anchor::TopLeft)
        );
    }

    #[test]
    fn offset_points_away_from_the_trigger() {
        let gap = px(4.0);
        assert_eq!(Placement::BottomStart.offset(gap).y, gap);
        assert_eq!(Placement::TopEnd.offset(gap).y, -gap);
        assert_eq!(Placement::Start.offset(gap).x, -gap);
        assert_eq!(Placement::End.offset(gap).x, gap);
    }
}
