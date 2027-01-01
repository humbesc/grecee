//! A floating surface anchored to a trigger, and a group that closes the others.
//!
//! Responsibility: show caller content beside a trigger while the caller says
//! it is open, keep it inside the window, and report dismissal. What the
//! content is, and whether it is open, stay with the caller (controlled).
//!
//! Layer: `popover`. It fades in and out through [`Presence`]; with reduced
//! motion it appears and disappears at once. When the preferred side does not
//! fit in the window the surface flips to the opposite side.
//!
//! Keyboard: focus moves into the surface when it opens. Escape dismisses it.
//! A click outside it dismisses it, except a click on the trigger, which is the
//! caller's own toggle.
//!
//! ```ignore
//! let group = Popovers::new();
//! Popover::new("filters")
//!     .group(&group)
//!     .placement(Placement::BottomStart)
//!     .trigger(Button::new("filters-button", "Filters").on_click({
//!         let group = group.clone();
//!         move |_, window, _| group.toggle("filters", window)
//!     }))
//!     .content(div().child("Hello"))
//! ```

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    Anchor, AnyElement, App, Bounds, ElementId, Entity, FocusHandle, Pixels, Point, Role,
    SharedString, Window, anchored, canvas, deferred, div, point, px,
};

use crate::motion::{FrameClock, MotionSettings, Presence};
use crate::msg::Msg;
use crate::surface::Glass as _;
use crate::theme::ThemeContextExt as _;

/// Which side of the trigger the surface prefers, and how it lines up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Placement {
    /// Below the trigger, left edges aligned.
    #[default]
    BottomStart,
    /// Below the trigger, right edges aligned.
    BottomEnd,
    /// Above the trigger, left edges aligned.
    TopStart,
    /// Above the trigger, right edges aligned.
    TopEnd,
    /// Left of the trigger, tops aligned.
    Start,
    /// Right of the trigger, tops aligned.
    End,
}

impl Placement {
    /// The trigger corner the surface attaches to, and the surface corner that
    /// sits on it.
    pub fn corners(self) -> (Anchor, Anchor) {
        match self {
            Placement::BottomStart => (Anchor::BottomLeft, Anchor::TopLeft),
            Placement::BottomEnd => (Anchor::BottomRight, Anchor::TopRight),
            Placement::TopStart => (Anchor::TopLeft, Anchor::BottomLeft),
            Placement::TopEnd => (Anchor::TopRight, Anchor::BottomRight),
            Placement::Start => (Anchor::TopLeft, Anchor::TopRight),
            Placement::End => (Anchor::TopRight, Anchor::TopLeft),
        }
    }

    /// The gap to leave between trigger and surface, as an offset that points
    /// away from the trigger. GPUI flips it together with the placement.
    pub fn offset(self, gap: Pixels) -> Point<Pixels> {
        match self {
            Placement::BottomStart | Placement::BottomEnd => point(px(0.0), gap),
            Placement::TopStart | Placement::TopEnd => point(px(0.0), -gap),
            Placement::Start => point(-gap, px(0.0)),
            Placement::End => point(gap, px(0.0)),
        }
    }
}

/// A set of popovers of which at most one is open. Cheap to clone; clones
/// share the same state. Keep one in caller state and pass it to each
/// [`Popover::group`].
#[derive(Clone, Default)]
pub struct Popovers {
    open: Rc<RefCell<Option<ElementId>>>,
}

impl Popovers {
    /// Creates a group with nothing open.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the popover with `id` is the open one.
    pub fn is_open(&self, id: &ElementId) -> bool {
        self.open.borrow().as_ref() == Some(id)
    }

    /// The id of the open popover, if any.
    pub fn current(&self) -> Option<ElementId> {
        self.open.borrow().clone()
    }

    /// Opens `id` and closes whichever was open.
    pub fn open(&self, id: impl Into<ElementId>, window: &mut Window) {
        *self.open.borrow_mut() = Some(id.into());
        window.refresh();
    }

    /// Closes whichever is open.
    pub fn close(&self, window: &mut Window) {
        *self.open.borrow_mut() = None;
        window.refresh();
    }

    /// Opens `id`, or closes it when it is already the open one.
    pub fn toggle(&self, id: impl Into<ElementId>, window: &mut Window) {
        let id = id.into();
        if self.is_open(&id) {
            self.close(window);
        } else {
            self.open(id, window);
        }
    }

    /// Closes the group only if `id` is the open one.
    fn close_if(&self, id: &ElementId) {
        let mut open = self.open.borrow_mut();
        if open.as_ref() == Some(id) {
            *open = None;
        }
    }
}

type Dismiss = Rc<dyn Fn(&mut Window, &mut App)>;

/// A floating surface next to a trigger.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    trigger: Option<AnyElement>,
    content: Option<AnyElement>,
    open: bool,
    placement: Placement,
    group: Option<Popovers>,
    label: Msg,
    on_dismiss: Option<Dismiss>,
}

impl Popover {
    /// Creates a closed popover with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            trigger: None,
            content: None,
            open: false,
            placement: Placement::default(),
            group: None,
            label: Msg::key("greece-overlay-popover-label"),
            on_dismiss: None,
        }
    }

    /// Sets the element the surface is anchored to.
    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(trigger.into_any_element());
        self
    }

    /// Sets what the surface shows.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// Sets whether the surface is shown. Ignored when a [`Popover::group`] is set.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Sets the preferred side and alignment.
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// Lets `group` decide whether this popover is open, so opening another
    /// popover of the group closes this one.
    pub fn group(mut self, group: &Popovers) -> Self {
        self.group = Some(group.clone());
        self
    }

    /// Overrides the accessible name of the surface.
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.label = label.into();
        self
    }

    /// Runs when Escape or an outside click asks to close. A popover in a group
    /// is closed in its group first.
    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }
}

/// Frame-to-frame state of one popover.
struct PopoverState {
    presence: Presence,
    clock: FrameClock,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    focus: FocusHandle,
    focused: bool,
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (state, open) = self.state(window, cx);
        let (opacity, mounted, bounds_cell, focus) = advance(&state, open, window, cx);

        let capture = bounds_cell.clone();
        let mut root = div()
            .id(self.id.clone())
            .relative()
            .child(
                canvas(move |bounds, _, _| capture.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .children(self.trigger);

        if let (true, Some(content)) = (mounted, self.content) {
            let trigger = bounds_cell.get();
            let (corner, anchor) = self.placement.corners();
            let gap = px(cx.theme().metrics.spacing_1);
            let margin = px(cx.theme().metrics.spacing_2);
            let dismiss = dismisser(self.group.clone(), self.id.clone(), self.on_dismiss);
            let surface = surface(&self.id, self.label.resolve(), &focus, opacity, cx)
                .on_key_down({
                    let esc = dismiss.clone();
                    move |event, window, cx| {
                        if event.keystroke.key == "escape" {
                            cx.stop_propagation();
                            esc(window, cx);
                        }
                    }
                })
                .on_mouse_down_out(move |event, window, cx| {
                    if !trigger.contains(&event.position) {
                        dismiss(window, cx);
                    }
                })
                .child(content);
            root = root.child(deferred(
                anchored()
                    .attach(trigger, corner)
                    .anchor(anchor)
                    .offset(self.placement.offset(gap))
                    .snap_to_window_with_margin(margin)
                    .child(surface),
            ));
        }
        root
    }
}

impl Popover {
    /// The keyed state, and whether the popover is open now.
    fn state(&self, window: &mut Window, cx: &mut App) -> (Entity<PopoverState>, bool) {
        let motion = cx.theme().metrics.motion;
        let state = window.use_keyed_state((self.id.clone(), "popover-state"), cx, |_, cx| {
            PopoverState {
                presence: Presence::new(false, motion.enter_ms, motion.exit_ms),
                clock: FrameClock::new(),
                trigger_bounds: Rc::default(),
                focus: cx.focus_handle(),
                focused: false,
            }
        });
        let open = match &self.group {
            Some(group) => group.is_open(&self.id),
            None => self.open,
        };
        (state, open)
    }
}

/// Steps the fade and takes focus when the popover opens. Returns opacity,
/// whether it is still mounted, the trigger bounds cell and the focus handle.
fn advance(
    state: &Entity<PopoverState>,
    open: bool,
    window: &mut Window,
    cx: &mut App,
) -> (f32, bool, Rc<Cell<Bounds<Pixels>>>, FocusHandle) {
    let settings = MotionSettings::from_app(cx);
    let (opacity, mounted, bounds_cell, focus, needs_focus) = state.update(cx, |s, _| {
        s.presence.set_present(open);
        let dt = s.clock.tick(Instant::now());
        s.presence.advance(dt, &settings);
        s.presence.request_frame(window);
        let needs_focus = open && !s.focused;
        s.focused = open;
        (
            s.presence.opacity(),
            s.presence.mounted(),
            s.trigger_bounds.clone(),
            s.focus.clone(),
            needs_focus,
        )
    });
    if needs_focus {
        window.focus(&focus, cx);
    }
    (opacity, mounted, bounds_cell, focus)
}

/// Closes the popover in its group, then tells the caller.
fn dismisser(
    group: Option<Popovers>,
    id: ElementId,
    on_dismiss: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
) -> impl Fn(&mut Window, &mut App) + Clone {
    let on_dismiss = on_dismiss.clone();
    move |window: &mut Window, cx: &mut App| {
        if let Some(group) = &group {
            group.close_if(&id);
        }
        if let Some(on_dismiss) = &on_dismiss {
            on_dismiss(window, cx);
        }
        window.refresh();
    }
}

/// The floating box: role, name, focus and the popover surface.
fn surface(
    id: &ElementId,
    label: SharedString,
    focus: &FocusHandle,
    opacity: f32,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let metrics = &cx.theme().metrics;
    div()
        .id((id.clone(), "surface"))
        .accessibility_id(format!("{id}-surface"))
        .role(Role::Dialog)
        .aria_label(label)
        .track_focus(focus)
        .occlude()
        .opacity(opacity)
        .p(px(metrics.spacing_3))
        .rounded(px(metrics.radius_md))
        .popover_surface(cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_keeps_one_open() {
        let group = Popovers::new();
        let (a, b): (ElementId, ElementId) = ("a".into(), "b".into());
        *group.open.borrow_mut() = Some(a.clone());
        assert!(group.is_open(&a) && !group.is_open(&b));
        *group.open.borrow_mut() = Some(b.clone());
        assert!(!group.is_open(&a) && group.is_open(&b));
        group.close_if(&a);
        assert!(group.is_open(&b), "closing a non-open id changes nothing");
        group.close_if(&b);
        assert!(!group.is_open(&b));
    }

    #[test]
    fn placements_attach_to_the_opposite_corner_of_the_surface() {
        let (corner, anchor) = Placement::BottomStart.corners();
        assert_eq!((corner, anchor), (Anchor::BottomLeft, Anchor::TopLeft));
        assert_eq!(
            Placement::End.corners(),
            (Anchor::TopRight, Anchor::TopLeft)
        );
    }

    #[test]
    fn offset_points_away_from_the_trigger() {
        let gap = px(4.0);
        assert_eq!(Placement::BottomStart.offset(gap).y, gap);
        assert_eq!(Placement::TopEnd.offset(gap).y, -gap);
        assert_eq!(Placement::Start.offset(gap).x, -gap);
        assert_eq!(Placement::End.offset(gap).x, gap);
    }
}
