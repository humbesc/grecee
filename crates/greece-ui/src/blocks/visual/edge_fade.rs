//! Visual block `EdgeFade`: a fade at a scroll edge (moved from `list/`, same API).
//!
//! Responsibility: draw a soft ramp from a color to transparent along one
//! edge of a region, so clipped content fades out instead of being cut.
//!
//! Place it inside a parent that is `relative()`. It sits on top of the content
//! and takes no pointer input. With [`EdgeFade::scroll`] it shows only while
//! there is more content past its edge. It has no accessibility node.
//!
//! ```ignore
//! div().relative().child(rows).child(EdgeFade::new(FadeEdge::Bottom).scroll(&handle))
//! ```
//!
//! shortcut: the fade is a gradient in a chosen color, so it matches only a
//! flat background. A blur-and-veil for busy backgrounds needs a blur layer
//! from `surface`; upgrade when a demo on a `SurfaceStage` needs it.

use gpui::prelude::*;
use gpui::{
    App, Hsla, Pixels, Point, ScrollHandle, Window, div, linear_color_stop, linear_gradient,
};

use crate::theme::ThemeContextExt as _;

/// The edge of a region a fade sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeEdge {
    /// The top edge.
    Top,
    /// The bottom edge.
    Bottom,
    /// The left edge.
    Left,
    /// The right edge.
    Right,
}

/// Offsets closer than this to an end count as being at the end, so a
/// fractional scroll position does not leave a faint fade.
const EDGE_EPSILON: f32 = 0.5;

/// Whether content is hidden past `edge`, given a region's scroll `offset`
/// (zero or negative) and `max` offset (zero or positive).
fn hidden_past(edge: FadeEdge, offset: Point<Pixels>, max: Point<Pixels>) -> bool {
    let epsilon = Pixels::from(EDGE_EPSILON);
    match edge {
        FadeEdge::Top => -offset.y > epsilon,
        FadeEdge::Bottom => max.y + offset.y > epsilon,
        FadeEdge::Left => -offset.x > epsilon,
        FadeEdge::Right => max.x + offset.x > epsilon,
    }
}

/// Gradient angle, in degrees, that runs from `edge` toward the inside.
/// GPUI measures 0 as bottom-to-top and 90 as left-to-right.
fn angle_from(edge: FadeEdge) -> f32 {
    match edge {
        FadeEdge::Top => 180.0,
        FadeEdge::Bottom => 0.0,
        FadeEdge::Left => 90.0,
        FadeEdge::Right => 270.0,
    }
}

/// A fade along one edge of a region.
#[derive(IntoElement)]
pub struct EdgeFade {
    edge: FadeEdge,
    length: Option<Pixels>,
    color: Option<Hsla>,
    scroll: Option<ScrollHandle>,
}

impl EdgeFade {
    /// A fade along `edge`.
    pub fn new(edge: FadeEdge) -> Self {
        Self {
            edge,
            length: None,
            color: None,
            scroll: None,
        }
    }

    /// How far the fade reaches into the region. Default: one large row.
    pub fn length(mut self, length: Pixels) -> Self {
        self.length = Some(length);
        self
    }

    /// The color the content fades into. Default: the theme's surface.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Shows the fade only while the region tracked by `handle` has content
    /// past this edge.
    pub fn scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        self
    }
}

impl EdgeFade {
    /// Whether the region tracked by `handle` has content past `edge`.
    /// Other components use it to enable or disable their own controls.
    pub fn has_more(edge: FadeEdge, handle: &ScrollHandle) -> bool {
        hidden_past(edge, handle.offset(), handle.max_offset())
    }
}

impl RenderOnce for EdgeFade {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let length = self
            .length
            .unwrap_or_else(|| gpui::px(theme.metrics.row_height_lg));
        let color = self.color.unwrap_or(theme.surface);
        let shown = self
            .scroll
            .as_ref()
            .is_none_or(|handle| Self::has_more(self.edge, handle));

        let mut fade = div().absolute();
        fade = match self.edge {
            FadeEdge::Top => fade.top_0().left_0().right_0().h(length),
            FadeEdge::Bottom => fade.bottom_0().left_0().right_0().h(length),
            FadeEdge::Left => fade.left_0().top_0().bottom_0().w(length),
            FadeEdge::Right => fade.right_0().top_0().bottom_0().w(length),
        };
        if shown {
            // Opaque at the edge, transparent inside.
            fade = fade.bg(linear_gradient(
                angle_from(self.edge),
                linear_color_stop(color, 0.0),
                linear_color_stop(color.opacity(0.0), 1.0),
            ));
        }
        fade
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px};

    #[test]
    fn a_region_at_its_start_fades_only_the_end() {
        let offset = point(px(0.0), px(0.0));
        let max = point(px(0.0), px(300.0));
        assert!(!hidden_past(FadeEdge::Top, offset, max));
        assert!(hidden_past(FadeEdge::Bottom, offset, max));
    }

    #[test]
    fn a_region_scrolled_to_the_end_fades_only_the_start() {
        let offset = point(px(0.0), px(-300.0));
        let max = point(px(0.0), px(300.0));
        assert!(hidden_past(FadeEdge::Top, offset, max));
        assert!(!hidden_past(FadeEdge::Bottom, offset, max));
    }

    #[test]
    fn a_region_that_does_not_scroll_has_no_fade() {
        let zero = point(px(0.0), px(0.0));
        for edge in [
            FadeEdge::Top,
            FadeEdge::Bottom,
            FadeEdge::Left,
            FadeEdge::Right,
        ] {
            assert!(!hidden_past(edge, zero, zero));
        }
    }
}
