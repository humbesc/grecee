//! Behavior block `floating`: anchor a surface to bounds or a point (design 4.2).

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Bounds, IntoElement, Pixels, Point, anchored, canvas, deferred, px};

use crate::components::overlay::Placement;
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
}
