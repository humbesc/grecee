//! Drag and drop.
//!
//! Responsibility: let the user lift a [`Draggable`], carry a [`Ghost`] with
//! the pointer, and drop it on a [`DropTarget`] that shows where it will land
//! ([`DropPlace::Above`], `Below` or `Into`). What a drop means is the
//! caller's business: the target only reports `(payload, place)`.
//!
//! Layer: the ghost floats on the `popover` surface. Markers use the accent.
//!
//! Pointer: press and move to lift (gpui starts the drag). Keyboard: a
//! focused draggable moves with Alt+Up and Alt+Down (`on_nudge`), so a drag
//! is never the only way to reorder.
//!
//! ```ignore
//! Draggable::new("row-3", 3usize).label("row-label").grip(true).child(row)
//! DropTarget::<usize>::new("slot-3").allow_into(true).on_drop(|from, place, _, _| {}).child(row)
//! ```

use crate::blocks::{Scope, Slot};
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ElementId, Pixels, Point, Render, Role, SharedString, Window, div, px,
};

use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::surface::Glass as _;
use crate::theme::ThemeContextExt as _;

/// Where a dragged item lands relative to the target it is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPlace {
    /// Before the target (a line at its top edge).
    Above,
    /// After the target (a line at its bottom edge).
    Below,
    /// Inside the target (an outline around it).
    Into,
}

/// Picks the place for a pointer at `fraction` (0 top, 1 bottom) of the
/// target's height. With `allow_into` the middle half is `Into`.
pub fn drop_place(fraction: f32, allow_into: bool) -> DropPlace {
    if allow_into {
        if fraction < 0.25 {
            DropPlace::Above
        } else if fraction > 0.75 {
            DropPlace::Below
        } else {
            DropPlace::Into
        }
    } else if fraction < 0.5 {
        DropPlace::Above
    } else {
        DropPlace::Below
    }
}

/// The place for a pointer at `position` over `bounds`, or `None` outside.
fn place_at(
    bounds: Bounds<Pixels>,
    position: Point<Pixels>,
    allow_into: bool,
) -> Option<DropPlace> {
    if !bounds.contains(&position) || bounds.size.height <= px(0.0) {
        return None;
    }
    let fraction = (position.y - bounds.origin.y) / bounds.size.height;
    Some(drop_place(fraction, allow_into))
}

/// The drag ghost: a small card with the dragged item's name that follows the
/// pointer. Built by [`Draggable`]; public so a caller can reuse its look.
///
/// The label is resolved once, when the ghost is made (at the start of a
/// drag), not on every frame; the caller passes a [`Msg`], never raw text.
pub struct Ghost {
    label: SharedString,
}

impl Ghost {
    /// Creates a ghost showing `label`.
    pub fn new(label: impl Into<Msg>) -> Self {
        Self {
            label: label.into().resolve(),
        }
    }
}

impl Render for Ghost {
    fn render(&mut self, _window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let m = &theme.metrics;
        div()
            .px(px(m.spacing_3))
            .py(px(m.spacing_2))
            .rounded(px(m.radius_md))
            .popover_surface(cx)
            .text_size(px(m.font_size_md))
            .text_color(theme.popover_foreground)
            .opacity(0.9)
            .child(self.label.clone())
    }
}

/// The six-dot handle that says "you can drag this".
#[derive(IntoElement)]
pub struct Grip;

impl RenderOnce for Grip {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .px(px(theme.metrics.spacing_1))
            .text_color(theme.text_secondary)
            .cursor_grab()
            .child("⠿")
    }
}

type NudgeFn = Rc<dyn Fn(i32, &mut Window, &mut App)>;

/// Wraps content so it can be lifted and dropped on a [`DropTarget`] of the
/// same payload type `T`.
#[derive(IntoElement)]
pub struct Draggable<T: 'static> {
    id: ElementId,
    payload: T,
    label: Msg,
    grip: bool,
    disabled: bool,
    child: Option<AnyElement>,
    on_nudge: Option<NudgeFn>,
}

impl<T: 'static> Draggable<T> {
    /// Creates a draggable carrying `payload`.
    pub fn new(id: impl Into<ElementId>, payload: T) -> Self {
        Self {
            id: id.into(),
            payload,
            label: Msg::key("greece-interaction-draggable"),
            grip: false,
            disabled: false,
            child: None,
            on_nudge: None,
        }
    }

    /// Names the item, for the ghost and for assistive technology.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = label.into();
        self
    }

    /// Shows a [`Grip`] handle before the content.
    pub fn grip(mut self, grip: bool) -> Self {
        self.grip = grip;
        self
    }

    /// Turns dragging off.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the content.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.child = Some(child.into_any_element());
        self
    }

    /// Runs with `-1` (Alt+Up) or `1` (Alt+Down) on the focused item: the
    /// keyboard way to move it.
    pub fn on_nudge(mut self, handler: impl Fn(i32, &mut Window, &mut App) + 'static) -> Self {
        self.on_nudge = Some(Rc::new(handler));
        self
    }
}

impl<T: 'static> RenderOnce for Draggable<T> {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let label = self.label.resolve();
        let ghost_label = label.clone();
        let base = div()
            .flex()
            .items_center()
            .rounded(px(theme.metrics.radius_md))
            .children(self.grip.then_some(Grip))
            .children(self.child);
        let mut el = interactive(
            base,
            Interaction {
                id: self.id,
                role: Role::Group,
                label,
                disabled: self.disabled,
                focus: None,
                focusable: self.on_nudge.is_some(),
            },
        );
        if self.disabled {
            return el;
        }
        el = el.cursor_grab().on_drag(self.payload, move |_, _, _, cx| {
            cx.new(|_| Ghost {
                label: ghost_label.clone(),
            })
        });
        if let Some(nudge) = self.on_nudge {
            el = el.on_key_down(move |event, window, cx| {
                let k = &event.keystroke;
                if k.modifiers.alt {
                    let by = match k.key.as_str() {
                        "up" => -1,
                        "down" => 1,
                        _ => return,
                    };
                    nudge(by, window, cx);
                    cx.stop_propagation();
                }
            });
        }
        el
    }
}

type Accepts<T> = Rc<dyn Fn(&T) -> bool>;
type DropFn<T> = Rc<dyn Fn(&T, DropPlace, &mut Window, &mut App)>;

/// A region that accepts [`Draggable`]s of payload type `T` and shows a
/// marker where the drop would land.
#[derive(IntoElement)]
pub struct DropTarget<T: 'static> {
    id: ElementId,
    allow_into: bool,
    accepts: Option<Accepts<T>>,
    on_drop: Option<DropFn<T>>,
    child: Option<AnyElement>,
}

impl<T: 'static> DropTarget<T> {
    /// Creates a target with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            allow_into: false,
            accepts: None,
            on_drop: None,
            child: None,
        }
    }

    /// Lets the middle of the target mean "inside" (a folder).
    pub fn allow_into(mut self, allow: bool) -> Self {
        self.allow_into = allow;
        self
    }

    /// Refuses payloads for which `accepts` is false: no marker, no drop.
    pub fn accepts(mut self, accepts: impl Fn(&T) -> bool + 'static) -> Self {
        self.accepts = Some(Rc::new(accepts));
        self
    }

    /// Runs when an accepted payload is dropped, with the place it landed.
    pub fn on_drop(
        mut self,
        handler: impl Fn(&T, DropPlace, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_drop = Some(Rc::new(handler));
        self
    }

    /// Sets the content.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.child = Some(child.into_any_element());
        self
    }
}

impl<T: 'static> RenderOnce for DropTarget<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            Scope::new(&self.id).slot(
                Slot::Part("drop-place"),
                window,
                cx,
                |_, _| None::<DropPlace>,
            );
        if !cx.has_active_drag() && state.read(cx).is_some() {
            state.update(cx, |s, _| *s = None);
        }
        let place = *state.read(cx);
        let theme = cx.theme().clone();
        let m = &theme.metrics;
        let line = px(m.focus_ring_width);
        let allow_into = self.allow_into;

        let (move_state, drop_state) = (state.clone(), state);
        let (move_ok, drop_ok) = (self.accepts.clone(), self.accepts);
        let on_drop = self.on_drop;

        let mut root = div()
            .id(self.id)
            .relative()
            .on_drag_move::<T>(move |event, window, cx| {
                let accepted = move_ok.as_ref().is_none_or(|ok| ok(event.drag(cx)));
                let next = accepted
                    .then(|| place_at(event.bounds, event.event.position, allow_into))
                    .flatten();
                if *move_state.read(cx) != next {
                    move_state.update(cx, |s, _| *s = next);
                    window.refresh();
                }
            })
            .can_drop(move |any, _, _| {
                any.downcast_ref::<T>()
                    .is_some_and(|v| drop_ok.as_ref().is_none_or(|ok| ok(v)))
            })
            .on_drop::<T>(move |value, window, cx| {
                let place = drop_state.update(cx, |s, _| s.take());
                let fallback = if allow_into {
                    DropPlace::Into
                } else {
                    DropPlace::Below
                };
                if let Some(handler) = &on_drop {
                    handler(value, place.unwrap_or(fallback), window, cx);
                }
                window.refresh();
            })
            .children(self.child);

        if let Some(place) = place {
            let marker = div().absolute().bg(theme.accent);
            root = root.child(match place {
                DropPlace::Above => marker.top_0().left_0().right_0().h(line),
                DropPlace::Below => marker.bottom_0().left_0().right_0().h(line),
                DropPlace::Into => div()
                    .absolute()
                    .inset_0()
                    .rounded(px(m.radius_md))
                    .border(line)
                    .border_color(theme.accent)
                    .bg(theme.selection),
            });
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    #[test]
    fn without_into_the_halves_split_at_the_middle() {
        assert_eq!(drop_place(0.0, false), DropPlace::Above);
        assert_eq!(drop_place(0.49, false), DropPlace::Above);
        assert_eq!(drop_place(0.5, false), DropPlace::Below);
        assert_eq!(drop_place(1.0, false), DropPlace::Below);
    }

    #[test]
    fn with_into_the_middle_half_is_inside() {
        assert_eq!(drop_place(0.1, true), DropPlace::Above);
        assert_eq!(drop_place(0.25, true), DropPlace::Into);
        assert_eq!(drop_place(0.75, true), DropPlace::Into);
        assert_eq!(drop_place(0.9, true), DropPlace::Below);
    }

    #[test]
    fn outside_the_bounds_there_is_no_place() {
        let b = Bounds::new(point(px(10.0), px(10.0)), size(px(100.0), px(40.0)));
        assert_eq!(place_at(b, point(px(5.0), px(20.0)), false), None);
        assert_eq!(
            place_at(b, point(px(50.0), px(12.0)), false),
            Some(DropPlace::Above)
        );
        assert_eq!(
            place_at(b, point(px(50.0), px(48.0)), false),
            Some(DropPlace::Below)
        );
        let empty = Bounds::new(point(px(0.0), px(0.0)), size(px(10.0), px(0.0)));
        assert_eq!(place_at(empty, point(px(1.0), px(0.0)), false), None);
    }
}
