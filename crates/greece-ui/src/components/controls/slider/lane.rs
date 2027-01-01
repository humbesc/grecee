//! The drawn lane shared by `Slider` and `RangeSlider`.
//!
//! Responsibility: draw the track, the filled part and one to two handles,
//! and turn pointer, keyboard and screen-reader input into value changes
//! through one callback. The numbers come from `Scale`; the caller decides
//! what a change means.
//!
//! Layer: sits on whatever surface holds it. States: default, hover, pressed
//! (dragging), focus-visible, disabled.

use std::rc::Rc;
use std::sync::Arc;

use gpui::accesskit::{Action, Orientation};
use gpui::prelude::*;
use gpui::{
    App, Bounds, ElementId, Empty, FocusHandle, KeyDownEvent, MouseButton, Pixels, Role, Stateful,
    Window, canvas, div, px, relative,
};

use super::scale::{Scale, limits, nearest};
use crate::interactive::{Interaction, interactive};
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
struct SliderDrag;

/// What survives between frames: the measured lane, the handle being
/// dragged and one focus handle per slider handle.
struct LaneState {
    bounds: Bounds<Pixels>,
    drag: Option<usize>,
    focus: Vec<FocusHandle>,
}

/// Everything a lane needs to draw and to report.
pub(super) struct Lane {
    pub id: ElementId,
    pub scale: Scale,
    pub values: Vec<f32>,
    /// Accessible name of each handle.
    pub names: Vec<Msg>,
    pub disabled: bool,
    /// Show the value bubble above a handle while it is dragged or focused.
    pub bubble: bool,
    pub text: ValueText,
    pub on_change: Option<OnChange>,
}

/// Value at the pointer's horizontal position, as a share of the lane.
fn pointer_fraction(bounds: Bounds<Pixels>, x: Pixels) -> Option<f32> {
    let width = bounds.size.width.as_f32();
    (width > 0.0).then(|| ((x - bounds.left()).as_f32() / width).clamp(0.0, 1.0))
}

/// Reports `value` for handle `index`, kept between its neighbours, if it changed.
fn emit(
    lane: &(Scale, Rc<[f32]>, Option<OnChange>),
    index: usize,
    value: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let (scale, values, on_change) = lane;
    let Some(on_change) = on_change else { return };
    let (low, high) = limits(scale, values, index);
    let value = value.clamp(low, high);
    if value != values[index] {
        on_change(index, value, window, cx);
    }
}

impl Lane {
    pub fn render(self, window: &mut Window, cx: &mut App) -> Stateful<gpui::Div> {
        let count = self.values.len();
        let state = window.use_keyed_state((self.id.clone(), "lane"), cx, |_, cx| LaneState {
            bounds: Bounds::default(),
            drag: None,
            focus: (0..count).map(|_| cx.focus_handle()).collect(),
        });
        let (drag, focus) = {
            let s = state.read(cx);
            (s.drag, s.focus.clone())
        };
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let thumb = metrics.control_height_sm * THUMB_SHARE;
        let track = metrics.spacing_1;
        let disabled = self.disabled;
        let scale = self.scale;
        let values: Rc<[f32]> = self.values.iter().copied().collect();
        let fractions: Vec<f32> = values.iter().map(|v| scale.fraction(*v)).collect();
        let shared = (scale, values.clone(), self.on_change.clone());

        // Filled part: from the start for one handle, between handles for two.
        let (fill_from, fill_to) = match fractions.as_slice() {
            [only] => (0.0, *only),
            [low, high, ..] => (*low, *high),
            [] => (0.0, 0.0),
        };
        let (track_color, fill_color, edge_color) = if disabled {
            (
                theme.surface_active,
                theme.text_disabled,
                theme.text_disabled,
            )
        } else {
            (theme.surface_active, theme.progress, theme.progress)
        };
        let lane = div()
            .relative()
            .w_full()
            .h(px(thumb))
            .child(
                div()
                    .absolute()
                    .top(px((thumb - track) / 2.0))
                    .left_0()
                    .right_0()
                    .h(px(track))
                    .rounded(px(metrics.radius_full))
                    .bg(track_color),
            )
            .child(
                div()
                    .absolute()
                    .top(px((thumb - track) / 2.0))
                    .left(relative(fill_from))
                    .w(relative(fill_to - fill_from))
                    .h(px(track))
                    .rounded(px(metrics.radius_full))
                    .bg(fill_color),
            )
            .child({
                let state = state.clone();
                canvas(
                    move |bounds, _, cx| state.update(cx, |s, _| s.bounds = bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full()
            })
            .children((0..count).map(|i| {
                let handle = focus[i].clone();
                let focused = handle.is_focused(window);
                let shown = self.bubble && !disabled && (drag == Some(i) || focused);
                let name = self.names[i].resolve();
                let text = (self.text)(values[i]).resolve();
                let mut el = interactive(
                    div()
                        .absolute()
                        .top_0()
                        .left(relative(fractions[i]))
                        .ml(px(-thumb / 2.0))
                        .size(px(thumb))
                        .rounded(px(metrics.radius_full))
                        .border(px(metrics.border_width * 2.0))
                        .border_color(edge_color)
                        .bg(if disabled {
                            theme.surface_hover
                        } else {
                            theme.surface
                        }),
                    Interaction {
                        id: handle_id(&self.id, count, i),
                        role: Role::Slider,
                        label: name,
                        disabled,
                        focus: Some(handle),
                        focusable: true,
                    },
                )
                .aria_numeric_value(f64::from(values[i]))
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
                let key_lane = shared.clone();
                el = el.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let current = key_lane.1[i];
                    if let Some(next) = key_lane.0.key_target(current, &event.keystroke.key) {
                        emit(&key_lane, i, next, window, cx);
                        cx.stop_propagation();
                    }
                });
                for (action, key) in [(Action::Increment, "right"), (Action::Decrement, "left")] {
                    let action_lane = shared.clone();
                    el = el.on_a11y_action(action, move |_, window, cx| {
                        if let Some(next) = action_lane.0.key_target(action_lane.1[i], key) {
                            emit(&action_lane, i, next, window, cx);
                        }
                    });
                }
                if shown {
                    el = el.child(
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
                            ),
                    );
                }
                el
            }));

        let mut root = div()
            .id(ElementId::NamedChild(
                Arc::new(self.id.clone()),
                "lane".into(),
            ))
            .flex()
            .items_center()
            .w_full()
            .h(px(metrics.control_height_sm))
            .px(px(thumb / 2.0))
            .child(lane);
        if disabled || self.on_change.is_none() {
            return root;
        }

        let press = (shared.clone(), state.clone(), focus);
        let drag_lane = (shared, state.clone());
        root = root
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let (lane, state, focus) = &press;
                let bounds = state.read(cx).bounds;
                let Some(f) = pointer_fraction(bounds, event.position.x) else {
                    return;
                };
                let i = nearest(&lane.0, &lane.1, f);
                state.update(cx, |s, cx| {
                    s.drag = Some(i);
                    cx.notify();
                });
                window.focus(&focus[i], cx);
                // Pressing on the handle itself starts a drag without a jump.
                let on_handle = (lane.0.fraction(lane.1[i]) - f).abs() * bounds.size.width.as_f32()
                    <= thumb / 2.0;
                if !on_handle {
                    emit(lane, i, lane.0.at_fraction(f), window, cx);
                }
                cx.stop_propagation();
            })
            .on_drag_move::<SliderDrag>(move |event, window, cx| {
                let (lane, state) = &drag_lane;
                let (drag, bounds) = {
                    let s = state.read(cx);
                    (s.drag, s.bounds)
                };
                let (Some(i), Some(f)) = (drag, pointer_fraction(bounds, event.event.position.x))
                else {
                    return;
                };
                emit(lane, i, lane.0.at_fraction(f), window, cx);
            })
            .on_drag(SliderDrag, |_, _, _, cx| cx.new(|_| Empty));
        let (up, up_out) = (state.clone(), state);
        root.on_mouse_up(MouseButton::Left, move |_, _, cx| end_drag(&up, cx))
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| end_drag(&up_out, cx))
    }
}

fn end_drag(state: &gpui::Entity<LaneState>, cx: &mut App) {
    state.update(cx, |s, cx| {
        s.drag = None;
        cx.notify();
    });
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
