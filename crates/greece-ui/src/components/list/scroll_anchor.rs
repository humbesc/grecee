//! Keeps the leading edge of a scroll region in place.
//!
//! Responsibility: when content above an element grows or shrinks, move the
//! scroll offset by the same amount so the element stays where the reader
//! sees it.
//!
//! Wrap the element that should hold still (for example the first visible
//! row) inside a region that tracks `handle`. The anchor measures its own
//! position in content space, not on screen, so scrolling by the user does not
//! count as movement. At offset zero nothing is corrected: a region at its
//! start keeps following its start.
//!
//! ```ignore
//! ScrollAnchor::new("first-visible", &handle).child(row)
//! ```
//!
//! shortcut: the correction lands one frame after the change, because the
//! region has already placed its children when the anchor measures. Upgrade
//! if a visible one-frame jump shows up in practice.

use gpui::{
    AnyElement, App, Axis, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, Point, ScrollHandle, Window, div, point,
};

/// Offset change that keeps an anchor still.
///
/// `before` and `now` are the anchor's positions in content space. `offset`
/// is the region's scroll offset (zero or negative). Returns the amount to
/// add to the offset, which is zero when nothing moved or the region is at its
/// start.
fn correction(before: Option<Pixels>, now: Pixels, offset: Pixels) -> Pixels {
    match before {
        Some(before) if offset != Pixels::ZERO => before - now,
        _ => Pixels::ZERO,
    }
}

/// The element's position in content space along `axis`.
fn content_position(
    bounds: Bounds<Pixels>,
    region: Bounds<Pixels>,
    offset: Point<Pixels>,
    axis: Axis,
) -> Pixels {
    match axis {
        Axis::Vertical => bounds.origin.y - (region.origin.y + offset.y),
        Axis::Horizontal => bounds.origin.x - (region.origin.x + offset.x),
    }
}

/// An element that keeps its place in a scroll region.
pub struct ScrollAnchor {
    id: ElementId,
    handle: ScrollHandle,
    axis: Axis,
    children: Vec<AnyElement>,
}

impl ScrollAnchor {
    /// An anchor in the region that tracks `handle`. Vertical by default.
    pub fn new(id: impl Into<ElementId>, handle: &ScrollHandle) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            axis: Axis::Vertical,
            children: Vec::new(),
        }
    }

    /// Anchors against horizontal changes instead of vertical ones.
    pub fn horizontal(mut self) -> Self {
        self.axis = Axis::Horizontal;
        self
    }
}

impl ParentElement for ScrollAnchor {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Element for ScrollAnchor {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut inner = div()
            .children(std::mem::take(&mut self.children))
            .into_any_element();
        let layout_id = inner.request_layout(window, cx);
        (layout_id, inner)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        inner: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        inner.prepaint(window, cx);
        let Some(id) = id else { return };
        let offset = self.handle.offset();
        let now = content_position(bounds, self.handle.bounds(), offset, self.axis);
        let before = window.with_element_state(id, |before: Option<Option<Pixels>>, _| {
            let before = before.flatten();
            (before, Some(now))
        });
        let along = match self.axis {
            Axis::Vertical => offset.y,
            Axis::Horizontal => offset.x,
        };
        let delta = correction(before, now, along);
        if delta != Pixels::ZERO {
            let corrected = match self.axis {
                Axis::Vertical => point(offset.x, offset.y + delta),
                Axis::Horizontal => point(offset.x + delta, offset.y),
            };
            self.handle.set_offset(corrected);
            window.request_animation_frame();
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        inner: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        inner.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn content_growing_above_pushes_the_offset_the_other_way() {
        // The anchor moved 30 px down in content space, so scroll 30 px further.
        assert_eq!(correction(Some(px(100.0)), px(130.0), px(-50.0)), px(-30.0));
        assert_eq!(correction(Some(px(100.0)), px(80.0), px(-50.0)), px(20.0));
    }

    #[test]
    fn nothing_moves_at_the_start_or_on_the_first_frame() {
        assert_eq!(correction(Some(px(100.0)), px(130.0), px(0.0)), px(0.0));
        assert_eq!(correction(None, px(130.0), px(-50.0)), px(0.0));
        assert_eq!(correction(Some(px(100.0)), px(100.0), px(-50.0)), px(0.0));
    }
}
