//! Slider input: how pointer, keyboard and screen-reader events become value changes.
//!
//! Responsibility: turn input events on a lane into calls of its change callback.
//! Drawing lives in `lane`; the number math in `scale`.

use std::rc::Rc;

use gpui::accesskit::Action;
use gpui::prelude::*;
use gpui::{
    App, Bounds, Div, Entity, FocusHandle, KeyDownEvent, MouseButton, Pixels, Stateful, Window,
};

use super::lane::{LaneState, OnChange, SliderDrag};
use super::scale::{Scale, limits, nearest};

/// What an input handler needs: the scale, the current values and the callback.
pub(super) type Shared = (Scale, Rc<[f32]>, Option<OnChange>);

/// Value at the pointer's horizontal position, as a share of the lane.
fn pointer_fraction(bounds: Bounds<Pixels>, x: Pixels) -> Option<f32> {
    let width = bounds.size.width.as_f32();
    (width > 0.0).then(|| ((x - bounds.left()).as_f32() / width).clamp(0.0, 1.0))
}

/// Reports `value` for handle `index`, kept between its neighbours, if it changed.
fn emit(lane: &Shared, index: usize, value: f32, window: &mut Window, cx: &mut App) {
    let (scale, values, on_change) = lane;
    let Some(on_change) = on_change else { return };
    let (low, high) = limits(scale, values, index);
    let value = value.clamp(low, high);
    if value != values[index] {
        on_change(index, value, window, cx);
    }
}

fn end_drag(state: &Entity<LaneState>, cx: &mut App) {
    state.update(cx, |s, cx| {
        s.drag = None;
        cx.notify();
    });
}

/// Adds the keyboard and screen-reader actions of handle `i`.
pub(super) fn wire_handle(mut el: Stateful<Div>, shared: &Shared, i: usize) -> Stateful<Div> {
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
    el
}

/// Adds press, drag and release handling to the lane root. `thumb` is the
/// handle diameter: a press within half of it of a handle starts a drag
/// without a jump.
pub(super) fn wire_pointer(
    root: Stateful<Div>,
    shared: Shared,
    state: Entity<LaneState>,
    focus: Vec<FocusHandle>,
    thumb: f32,
) -> Stateful<Div> {
    let press = (shared.clone(), state.clone(), focus);
    let drag_lane = (shared, state.clone());
    let root = root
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
            let on_handle =
                (lane.0.fraction(lane.1[i]) - f).abs() * bounds.size.width.as_f32() <= thumb / 2.0;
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
        .on_drag(SliderDrag, |_, _, _, cx| cx.new(|_| gpui::Empty));
    let (up, up_out) = (state.clone(), state);
    root.on_mouse_up(MouseButton::Left, move |_, _, cx| end_drag(&up, cx))
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| end_drag(&up_out, cx))
}
