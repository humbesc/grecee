//! A side panel with a resize grip.
//!
//! Named `SidePanel` because `greece-core` already exports `Panel`.
//!
//! Responsibility: draw a fixed-edge panel whose width the user can
//! drag, and report the width they ask for. The width stays with the caller
//! (controlled), so the caller decides whether to apply or save it.
//!
//! Layer: `surface` (sidebar fill). States: default, grip hover, grip
//! focus-visible. The grip lies on the edge facing the content. With
//! [`SidePanel::clear_scrollbar`] the content keeps a gutter next to the grip,
//! so a scrollbar at that edge is not under the pointer target of the grip.
//!
//! Keyboard: Tab focuses the grip. Left and Right arrows change the width by
//! one step (toward the content grows a Left panel, and shrinks a Right one).
//!
//! ```ignore
//! SidePanel::new("library", width)
//!     .min(px(180.0))
//!     .max(px(480.0))
//!     .on_resize(|next, _window, _cx| { /* store `next` */ })
//!     .child(content)
//! ```

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Div, ElementId, Empty, MouseButton, Pixels, Role, SharedString,
    Stateful, Window, div, px,
};

use super::child_id;
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

/// Which window edge the panel sits against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelSide {
    /// Against the left edge. The grip is on the right.
    #[default]
    Left,
    /// Against the right edge. The grip is on the left.
    Right,
}

/// The value carried while a grip is dragged: whose grip it is.
struct PanelDrag(ElementId);

/// The width for a pointer at `pointer_x` (window x) over a panel whose bounds are `bounds`.
fn dragged_width(
    side: PanelSide,
    pointer_x: f32,
    bounds_left: f32,
    bounds_right: f32,
    min: f32,
    max: f32,
) -> f32 {
    let raw = match side {
        PanelSide::Left => pointer_x - bounds_left,
        PanelSide::Right => bounds_right - pointer_x,
    };
    raw.clamp(min, max.max(min))
}

/// The width after an arrow key, or `None` for a key that is not ours.
fn keyed_width(
    side: PanelSide,
    key: &str,
    width: f32,
    step: f32,
    min: f32,
    max: f32,
) -> Option<f32> {
    let toward_content = match (side, key) {
        (PanelSide::Left, "right") | (PanelSide::Right, "left") => step,
        (PanelSide::Left, "left") | (PanelSide::Right, "right") => -step,
        _ => return None,
    };
    Some((width + toward_content).clamp(min, max.max(min)))
}

type Resize = Rc<dyn Fn(Pixels, &mut Window, &mut App)>;

/// A resizable side panel.
#[derive(IntoElement)]
pub struct SidePanel {
    id: ElementId,
    width: Pixels,
    min: Option<Pixels>,
    max: Option<Pixels>,
    side: PanelSide,
    clear_scrollbar: bool,
    label: Option<Msg>,
    on_resize: Option<Resize>,
    children: Vec<AnyElement>,
}

impl SidePanel {
    /// Creates a panel with a stable id and its current width.
    pub fn new(id: impl Into<ElementId>, width: Pixels) -> Self {
        Self {
            id: id.into(),
            width,
            min: None,
            max: None,
            side: PanelSide::default(),
            clear_scrollbar: false,
            label: None,
            on_resize: None,
            children: Vec::new(),
        }
    }

    /// Sets the smallest width the grip allows. Defaults to `Metrics::min_content_width`.
    pub fn min(mut self, min: Pixels) -> Self {
        self.min = Some(min);
        self
    }

    /// Sets the largest width the grip allows. Defaults to no limit.
    pub fn max(mut self, max: Pixels) -> Self {
        self.max = Some(max);
        self
    }

    /// Sets the edge the panel sits against.
    pub fn side(mut self, side: PanelSide) -> Self {
        self.side = side;
        self
    }

    /// Keeps a gutter between the content and the grip, for a scrollbar at that edge.
    pub fn clear_scrollbar(mut self, clear: bool) -> Self {
        self.clear_scrollbar = clear;
        self
    }

    /// Sets the accessible name of the panel.
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Reports the width the user asks for.
    pub fn on_resize(mut self, handler: impl Fn(Pixels, &mut Window, &mut App) + 'static) -> Self {
        self.on_resize = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for SidePanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidePanel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let (min, max) = (
            self.min.map_or(metrics.min_content_width, Pixels::as_f32),
            self.max.map_or(f32::MAX, Pixels::as_f32),
        );
        let side = self.side;
        let gutter = if self.clear_scrollbar {
            metrics.scrollbar_width
        } else {
            metrics.spacing_0
        };
        let label = self
            .label
            .as_ref()
            .map_or_else(|| Msg::key("greece-panel-label").resolve(), Msg::resolve);

        let mut body = div().size_full().overflow_hidden();
        body = match side {
            PanelSide::Left => body.pr(px(gutter)),
            PanelSide::Right => body.pl(px(gutter)),
        };
        body = body.children(self.children);

        let mut grip = grip_element(&self.id, side, theme);
        let mut root = frame(&self.id, side, self.width, label, theme);
        if let Some(on_resize) = self.on_resize {
            let step = metrics.spacing_4;
            let keys = on_resize.clone();
            grip = with_keys(grip, side, self.width.as_f32(), step, (min, max), keys);
            root = with_drag(root, self.id.clone(), side, (min, max), on_resize);
            grip = grip.on_drag(PanelDrag(self.id), |_, _, _, cx| cx.new(|_| Empty));
        }
        root.child(body).child(grip)
    }
}

/// The resize grip on the edge facing the content.
fn grip_element(id: &ElementId, side: PanelSide, theme: &Theme) -> Stateful<Div> {
    let grip = div()
        .id(child_id(id, "grip"))
        .accessibility_id(child_id(id, "grip").to_string())
        .role(Role::Splitter)
        .aria_label(Msg::key("greece-panel-resize").resolve())
        .focusable()
        .tab_stop(true)
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(theme.metrics.scrollbar_hit_width))
        .cursor_col_resize()
        .bg(theme.resize_handle)
        .hover(|s| s.bg(theme.resize_handle_hover))
        .focus_visible(|s| s.bg(theme.border_focused));
    match side {
        PanelSide::Left => grip.right_0(),
        PanelSide::Right => grip.left_0(),
    }
}

/// The panel landmark with its fill and edge border.
fn frame(
    id: &ElementId,
    side: PanelSide,
    width: Pixels,
    label: SharedString,
    theme: &Theme,
) -> Stateful<Div> {
    let root = div()
        .id(id.clone())
        .accessibility_id(id.to_string())
        .role(Role::Complementary)
        .aria_label(label)
        .relative()
        .flex_none()
        .h_full()
        .w(width)
        .bg(theme.sidebar)
        .text_color(theme.text_primary);
    match side {
        PanelSide::Left => root.border_r(px(theme.metrics.border_width)),
        PanelSide::Right => root.border_l(px(theme.metrics.border_width)),
    }
    .border_color(theme.sidebar_border)
}

/// Lets the grip start a drag and step the width with the arrow keys.
fn with_keys(
    grip: Stateful<Div>,
    side: PanelSide,
    width: f32,
    step: f32,
    (min, max): (f32, f32),
    on_resize: Resize,
) -> Stateful<Div> {
    grip.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_key_down(move |event, window, cx| {
            if let Some(next) =
                keyed_width(side, event.keystroke.key.as_str(), width, step, min, max)
            {
                on_resize(px(next), window, cx);
                cx.stop_propagation();
            }
        })
}

/// Follows a grip drag that started on this panel.
fn with_drag(
    root: Stateful<Div>,
    id: ElementId,
    side: PanelSide,
    (min, max): (f32, f32),
    on_resize: Resize,
) -> Stateful<Div> {
    root.on_drag_move::<PanelDrag>(move |event, window, cx| {
        if event.drag(cx).0 != id {
            return;
        }
        let Bounds { origin, size } = event.bounds;
        let left = origin.x.as_f32();
        let next = dragged_width(
            side,
            event.event.position.x.as_f32(),
            left,
            left + size.width.as_f32(),
            min,
            max,
        );
        on_resize(px(next), window, cx);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_follows_the_pointer_and_clamps() {
        assert_eq!(
            dragged_width(PanelSide::Left, 300.0, 0.0, 250.0, 100.0, 400.0),
            300.0
        );
        assert_eq!(
            dragged_width(PanelSide::Left, 20.0, 0.0, 250.0, 100.0, 400.0),
            100.0
        );
        assert_eq!(
            dragged_width(PanelSide::Right, 700.0, 600.0, 1000.0, 100.0, 250.0),
            250.0
        );
        assert_eq!(
            dragged_width(PanelSide::Right, 800.0, 600.0, 1000.0, 100.0, 400.0),
            200.0
        );
    }

    #[test]
    fn arrows_grow_toward_the_content() {
        assert_eq!(
            keyed_width(PanelSide::Left, "right", 200.0, 16.0, 100.0, 400.0),
            Some(216.0)
        );
        assert_eq!(
            keyed_width(PanelSide::Right, "right", 200.0, 16.0, 100.0, 400.0),
            Some(184.0)
        );
        assert_eq!(
            keyed_width(PanelSide::Left, "left", 104.0, 16.0, 100.0, 400.0),
            Some(100.0)
        );
        assert_eq!(
            keyed_width(PanelSide::Left, "up", 200.0, 16.0, 100.0, 400.0),
            None
        );
    }
}
