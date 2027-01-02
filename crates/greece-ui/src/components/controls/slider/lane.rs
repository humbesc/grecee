//! The drawn lane shared by `Slider` and `RangeSlider`.
//!
//! Responsibility: draw the track, the filled part and one to two handles.
//! Input handling lives in `input`; the numbers come from `Scale`.
//!
//! Layer: sits on whatever surface holds it. States: default, hover, pressed
//! (dragging), focus-visible, disabled.

use crate::blocks::{Scope, Slot};
use std::rc::Rc;
use std::sync::Arc;

use gpui::accesskit::Orientation;
use gpui::prelude::*;
use gpui::{
    App, Bounds, ElementId, Entity, FocusHandle, Hsla, Pixels, SharedString, Stateful, Window,
    canvas, div, px, relative,
};

use super::input::{Shared, wire_handle, wire_pointer};
use super::scale::Scale;
use crate::blocks::ControlData;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// Handle diameter as a share of `control_height_sm`. A ratio, so it scales
/// with the theme; the track and the bubble gap use spacing tokens.
const THUMB_SHARE: f32 = 0.6;

/// Reports `(handle index, new value)`.
pub(super) type OnChange = Rc<dyn Fn(usize, f32, &mut Window, &mut App)>;

/// Turns a value into the text shown in the bubble and read aloud.
pub(super) type ValueText = Rc<dyn Fn(f32) -> Msg>;

/// Marker payload of a handle drag, so the lane only reacts to its own drags.
pub(super) struct SliderDrag;

/// What survives between frames: the measured lane, the handle being
/// dragged and one focus handle per slider handle.
pub(super) struct LaneState {
    pub bounds: Bounds<Pixels>,
    pub drag: Option<usize>,
    pub focus: Vec<FocusHandle>,
}

/// Everything a lane needs to draw and to report.
pub(super) struct Lane {
    /// Identity, disabled state, size and caller hooks; each handle gets a copy.
    pub base: ControlData,
    pub scale: Scale,
    pub values: Vec<f32>,
    /// Accessible name of each handle.
    pub names: Vec<Msg>,
    /// Show the value bubble above a handle while it is dragged or focused.
    pub bubble: bool,
    pub text: ValueText,
    pub on_change: Option<OnChange>,
}

/// Sizes and colors shared by the parts of one lane frame.
struct Look {
    thumb: f32,
    track: f32,
    edge: Hsla,
}

impl Lane {
    /// Draws the lane and wires its input. Returns the root element.
    pub fn render(self, window: &mut Window, cx: &mut App) -> Stateful<gpui::Div> {
        let count = self.values.len();
        let id = self.base.id.clone();
        let state = Scope::new(&id).slot(Slot::Part("lane"), window, cx, |_, cx| LaneState {
            bounds: Bounds::default(),
            drag: None,
            focus: (0..count)
                .map(|_| cx.focus_handle().tab_stop(true))
                .collect(),
        });
        let (drag, focus) = {
            let s = state.read(cx);
            (s.drag, s.focus.clone())
        };
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let height = self.base.frame.size.height(theme);
        let thumb = height * THUMB_SHARE;
        let disabled = self.base.disabled;
        let values: Rc<[f32]> = self.values.iter().copied().collect();
        let shared = (self.scale, values, self.on_change.clone());
        let look = Look {
            thumb,
            track: metrics.spacing_1,
            edge: if disabled {
                theme.text_disabled
            } else {
                theme.progress
            },
        };
        let lane = div()
            .relative()
            .w_full()
            .h(px(thumb))
            .child(self.track_bars(&look, cx))
            .child(measure(state.clone()))
            .children((0..count).map(|i| {
                let handle = focus[i].clone();
                let shown =
                    self.bubble && !disabled && (drag == Some(i) || handle.is_focused(window));
                self.handle(&look, &shared, i, handle, shown, window, cx)
            }));

        let root = div()
            .id(ElementId::NamedChild(Arc::new(id), "lane".into()))
            .flex()
            .items_center()
            .w_full()
            .h(px(height))
            .px(px(thumb / 2.0))
            .child(lane);
        if disabled || self.on_change.is_none() {
            return root;
        }
        wire_pointer(root, shared, state, focus, thumb)
    }

    /// The empty track and the filled part over it.
    fn track_bars(&self, look: &Look, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let radius = px(theme.metrics.radius_full);
        let top = px((look.thumb - look.track) / 2.0);
        let fractions: Vec<f32> = self
            .values
            .iter()
            .map(|v| self.scale.fraction(*v))
            .collect();
        // Filled part: from the start for one handle, between handles for two.
        let (from, to) = match fractions.as_slice() {
            [only] => (0.0, *only),
            [low, high, ..] => (*low, *high),
            [] => (0.0, 0.0),
        };
        let fill = if self.base.disabled {
            theme.text_disabled
        } else {
            theme.progress
        };
        div()
            .absolute()
            .size_full()
            .child(
                div()
                    .absolute()
                    .top(top)
                    .left_0()
                    .right_0()
                    .h(px(look.track))
                    .rounded(radius)
                    .bg(theme.surface_active),
            )
            .child(
                div()
                    .absolute()
                    .top(top)
                    .left(relative(from))
                    .w(relative(to - from))
                    .h(px(look.track))
                    .rounded(radius)
                    .bg(fill),
            )
    }

    // shortcut: eight arguments; group look, shared and focus into one struct when this grows.
    #[allow(clippy::too_many_arguments)]
    /// Handle `i`: its node, numeric value for screen readers, input and bubble.
    fn handle(
        &self,
        look: &Look,
        shared: &Shared,
        i: usize,
        focus: FocusHandle,
        shown: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<gpui::Div> {
        let (scale, disabled) = (self.scale, self.base.disabled);
        let value = self.values[i];
        let text = (self.text)(value).resolve();
        let mut data = self.base.clone();
        data.id = handle_id(&self.base.id, self.values.len(), i);
        data.name = Some(self.names[i].clone());
        data.focus = Some(focus);
        // The frame's layer is not used: the handle paints its own fill below.
        let el = data.wire(div(), window, cx);
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let mut el = el
            .absolute()
            .top_0()
            .left(relative(scale.fraction(value)))
            .ml(px(-look.thumb / 2.0))
            .size(px(look.thumb))
            .rounded(px(metrics.radius_full))
            .border(px(metrics.border_width * 2.0))
            .border_color(look.edge)
            .bg(if disabled {
                theme.surface_hover
            } else {
                theme.surface
            })
            .aria_numeric_value(f64::from(value))
            .aria_min_numeric_value(f64::from(scale.min))
            .aria_max_numeric_value(f64::from(scale.max))
            .aria_numeric_value_step(f64::from(if scale.step > 0.0 {
                scale.step
            } else {
                (scale.max - scale.min) / 100.0
            }))
            .aria_orientation(Orientation::Horizontal)
            .aria_value(text.clone());
        if disabled {
            return el;
        }
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(theme.surface_hover))
            .focus_visible(|s| s.border_color(theme.focus_ring).bg(theme.progress));
        el = wire_handle(el, shared, i);
        if shown {
            el = el.child(bubble(look.thumb, text, cx));
        }
        el
    }
}

/// An empty canvas that records the lane's bounds for pointer math.
fn measure(state: Entity<LaneState>) -> impl IntoElement {
    canvas(
        move |bounds, _, cx| state.update(cx, |s, _| s.bounds = bounds),
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// The value bubble above a handle.
fn bubble(thumb: f32, text: SharedString, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let metrics = &theme.metrics;
    div()
        .absolute()
        .bottom(px(thumb + metrics.spacing_1))
        .left_0()
        .w(px(thumb))
        .flex()
        .justify_center()
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .px(px(metrics.spacing_2))
                .py(px(metrics.spacing_1))
                .rounded(px(metrics.radius_sm))
                .border(px(metrics.border_width))
                .border_color(theme.border)
                .bg(theme.popover)
                .text_color(theme.popover_foreground)
                .text_size(px(metrics.font_size_sm))
                .child(text),
        )
}

/// Element id of handle `index`. A single handle uses the lane's own id, so
/// a caller's `Slider::new("volume", ..)` is the id of the slider node.
fn handle_id(id: &ElementId, count: usize, index: usize) -> ElementId {
    if count == 1 {
        id.clone()
    } else {
        ElementId::NamedChild(Arc::new(id.clone()), format!("handle-{index}").into())
    }
}
