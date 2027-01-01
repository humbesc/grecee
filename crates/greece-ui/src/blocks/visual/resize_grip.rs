//! Visual block `ResizeGrip`: the draggable edge of a resizable region.
//!
//! Responsibility: a transparent hit area of `scrollbar_hit_width` that draws
//! one thin line in [`ResizeHandleStyle`], shows a resize cursor, and fills
//! with the focus ring while keyboard focused. Callers add drag and key
//! handlers through [`ResizeGrip::element`].

use gpui::prelude::*;
use gpui::{App, Div, ElementId, Role, Stateful, Window, div, px};

use crate::msg::Msg;
use crate::surface::ResizeHandleStyle;
use crate::theme::{Theme, ThemeContextExt as _};

/// Which way the region resizes.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GripAxis {
    /// Changes the width: a vertical line on a left or right edge.
    #[default]
    Horizontal,
    /// Changes the height: a horizontal line on a top or bottom edge.
    Vertical,
}

/// Which edge of the parent the grip sits on. The parent must be `relative`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GripEdge {
    /// Left or top.
    Start,
    /// Right or bottom.
    #[default]
    End,
}

/// A resize grip on one edge of its parent.
#[derive(IntoElement)]
pub struct ResizeGrip {
    id: ElementId,
    axis: GripAxis,
    edge: GripEdge,
    label: Msg,
}

impl ResizeGrip {
    /// A grip with `id` and the accessible `label`.
    pub fn new(id: impl Into<ElementId>, label: Msg) -> Self {
        Self { id: id.into(), axis: GripAxis::default(), edge: GripEdge::default(), label }
    }

    /// Sets the resize axis.
    pub fn axis(mut self, axis: GripAxis) -> Self {
        self.axis = axis;
        self
    }

    /// Sets the edge of the parent it sits on.
    pub fn edge(mut self, edge: GripEdge) -> Self {
        self.edge = edge;
        self
    }

    /// The grip as a stateful div, for callers that add drag or key handlers.
    pub fn element(self, theme: &Theme) -> Stateful<Div> {
        let style = ResizeHandleStyle::from_theme(theme);
        let hit = px(theme.metrics.scrollbar_hit_width);
        let ring = theme.focus_ring;
        let horizontal = self.axis == GripAxis::Horizontal;
        let line = div().flex_none().bg(style.line);
        let line = if horizontal {
            line.w(style.line_width).h_full()
        } else {
            line.h(style.line_width).w_full()
        };
        let grip = div()
            .id(self.id)
            .role(Role::Splitter)
            .aria_label(self.label.resolve())
            .focusable()
            .tab_stop(true)
            .absolute()
            .flex()
            .occlude()
            .focus_visible(move |s| s.bg(ring))
            .child(line);
        // The line stays on the outer side of the hit area, where a border was.
        match (horizontal, self.edge) {
            (true, GripEdge::End) => grip.top_0().bottom_0().right_0().w(hit).flex_row().justify_end().cursor_col_resize(),
            (true, GripEdge::Start) => grip.top_0().bottom_0().left_0().w(hit).flex_row().justify_start().cursor_col_resize(),
            (false, GripEdge::End) => grip.left_0().right_0().bottom_0().h(hit).flex_col().justify_end().cursor_row_resize(),
            (false, GripEdge::Start) => grip.left_0().right_0().top_0().h(hit).flex_col().justify_start().cursor_row_resize(),
        }
    }
}

impl RenderOnce for ResizeGrip {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.element(cx.theme())
    }
}
