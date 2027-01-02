//! Behavior block `scroll_math`: paging math, offset sign helpers, keyed handle.
//!
//! Offsets follow GPUI: zero or negative, `max` zero or positive.

use crate::blocks::{Scope, Slot};
use gpui::{App, Axis, ElementId, Pixels, ScrollHandle, Window, point};

/// A page moves this share of the viewport, so a tenth of the old view stays
/// as context. Non-scaling ratio. The carousel passes its own smaller share.
pub const PAGE_SHARE: f32 = 0.9;

/// The offset after one page, kept inside `-max..=0`.
pub fn page_offset(
    offset: Pixels,
    max: Pixels,
    viewport: Pixels,
    forward: bool,
    share: f32,
) -> Pixels {
    let page = viewport * share;
    let target = if forward { offset - page } else { offset + page };
    target.clamp(-max.max(Pixels::ZERO), Pixels::ZERO)
}

/// Scrolls `axis` to `v` pixels from the start and keeps the other axis.
pub fn set_axis(handle: &ScrollHandle, axis: Axis, v: Pixels) {
    let o = handle.offset();
    handle.set_offset(match axis {
        Axis::Horizontal => point(-v, o.y),
        Axis::Vertical => point(o.x, -v),
    });
}

/// The handle for `id`, created on first use and kept between frames.
pub fn keyed_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> ScrollHandle {
    Scope::new(id)
        .slot(Slot::Scroll, window, cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    const MAX: f32 = 1000.0;
    const VIEW: f32 = 500.0;

    fn page(offset: f32, forward: bool) -> Pixels {
        page_offset(px(offset), px(MAX), px(VIEW), forward, 0.8)
    }

    #[test]
    fn next_moves_a_page_and_stops_at_the_end() {
        assert_eq!(page(0.0, true), px(-400.0));
        assert_eq!(page(-800.0, true), px(-1000.0));
    }

    #[test]
    fn previous_moves_a_page_and_stops_at_the_start() {
        assert_eq!(page(-600.0, false), px(-200.0));
        assert_eq!(page(-100.0, false), px(0.0));
    }

    #[test]
    fn a_row_that_fits_does_not_move() {
        assert_eq!(
            page_offset(px(0.0), px(0.0), px(500.0), true, 0.8),
            px(0.0)
        );
    }

    #[test]
    fn page_share_is_nine_tenths() {
        let v = page_offset(px(0.0), px(MAX), px(VIEW), true, PAGE_SHARE);
        assert_eq!(v, px(-450.0));
    }
}
