//! Visual block `ResizeGrip`: the draggable edge of a resizable region.
//!
//! Responsibility: a transparent hit area (default `scrollbar_hit_width`) that
//! draws one thin line in [`ResizeHandleStyle`], shows a resize cursor, and
//! fills with the focus ring while keyboard focused. Callers add drag and key
//! handlers through [`ResizeGrip::element`]. Hit width, line position, style
//! and the tab stop are opt-in; the defaults are the original look.

use gpui::prelude::*;
use gpui::{App, Div, ElementId, Pixels, Role, Stateful, Window, div, px};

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

/// Where the line sits inside the hit area.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LinePos {
    /// On the outer side of the hit area, where a border was.
    #[default]
    Outer,
    /// Centered in the hit area.
    Center,
}

/// A resize grip on one edge of its parent.
#[derive(IntoElement)]
pub struct ResizeGrip {
    id: ElementId,
    axis: GripAxis,
    edge: GripEdge,
    label: Msg,
    hit: Option<Pixels>,
    line: LinePos,
    style: Option<ResizeHandleStyle>,
    tab_stop: bool,
}

impl ResizeGrip {
    /// A grip with `id` and the accessible `label`.
    pub fn new(id: impl Into<ElementId>, label: Msg) -> Self {
        Self { id: id.into(), axis: GripAxis::default(), edge: GripEdge::default(),
            label,
            hit: None,
            line: LinePos::default(),
            style: None,
            tab_stop: true,
        }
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

    /// Sets the hit width (the height for a vertical grip). Default: the
    /// theme's `scrollbar_hit_width`.
    pub fn hit(mut self, hit: Pixels) -> Self {
        self.hit = Some(hit);
        self
    }

    /// Sets where the line sits in the hit area. Default: [`LinePos::Outer`].
    pub fn line(mut self, line: LinePos) -> Self {
        self.line = line;
        self
    }

    /// Sets the line style. Default: [`ResizeHandleStyle::from_theme`].
    pub fn style(mut self, style: ResizeHandleStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Whether Tab reaches the grip. Default: `true`. A grip with `false`
    /// still takes focus from a press.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// The grip as a stateful div, for callers that add drag or key handlers.
    pub fn element(self, theme: &Theme) -> Stateful<Div> {
        let style = self.style.unwrap_or_else(|| ResizeHandleStyle::from_theme(theme));
        let hit = self.hit.unwrap_or_else(|| px(theme.metrics.scrollbar_hit_width));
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
            .tab_stop(self.tab_stop)
            .absolute()
            .flex()
            .occlude()
            .focus_visible(move |s| s.bg(ring))
            .child(line);
        let center = self.line == LinePos::Center;
        // By default the line stays on the outer side of the hit area, where a border was.
        match (horizontal, self.edge) {
            (true, GripEdge::End) => {
                let g = grip.top_0().bottom_0().right_0().w(hit).flex_row().cursor_col_resize();
                if center { g.justify_center() } else { g.justify_end() }
            }
            (true, GripEdge::Start) => {
                let g = grip.top_0().bottom_0().left_0().w(hit).flex_row().cursor_col_resize();
                if center { g.justify_center() } else { g.justify_start() }
            }
            (false, GripEdge::End) => {
                let g = grip.left_0().right_0().bottom_0().h(hit).flex_col().cursor_row_resize();
                if center { g.justify_center() } else { g.justify_end() }
            }
            (false, GripEdge::Start) => {
                let g = grip.left_0().right_0().top_0().h(hit).flex_col().cursor_row_resize();
                if center { g.justify_center() } else { g.justify_start() }
            }
        }
    }
}

impl RenderOnce for ResizeGrip {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.element(cx.theme())
    }
}
