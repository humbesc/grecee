//! A horizontal multi-touch gesture recognizer.
//!
//! Responsibility: watch the two-finger (or touch) pan over its content and
//! report one [`SwipeDirection`] when the gesture ends, if it was mostly
//! horizontal and long enough. Mostly vertical gestures are ignored and are
//! never stopped, so a vertical scroll area inside keeps working.
//!
//! The direction is the way the fingers moved: `Right` means the content was
//! pulled right, which usually means "previous page".
//!
//! A `Swipe` sees the wheel events of a two-finger swipe even inside a page
//! that scrolls: a [`ScrollArea`](crate::ScrollArea) stops only events along
//! an axis it can scroll, so a sideways swipe over a vertical area reaches it.
//!
//! Keyboard: a gesture has no keys of its own, and `Swipe` is not focusable.
//! The keyboard way lives in the control that turns the same page: the arrow
//! keys of `Tabs`, `PageDots` or `Carousel`. Put one of them next to every
//! `Swipe` that changes what is shown. The wrapper is a labeled group
//! ([`Swipe::label`]) so assistive technology can name the swipe area.
//!
//! ```ignore
//! Swipe::new("pager").on_swipe(|dir, _, _| { /* turn the page */ }).child(page)
//! ```

use crate::blocks::{Scope, Slot};
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, ElementId, Role, ScrollDelta, TouchPhase, Window, div, px};

use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// The message key that names the area when the caller gives no label.
const LABEL_KEY: &str = "greece-interaction-swipe";
/// Height of one text line, in pixels, for wheel events counted in lines.
const LINE_HEIGHT_PX: f32 = 16.0;

/// Which way the fingers moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeDirection {
    /// Fingers moved left.
    Left,
    /// Fingers moved right.
    Right,
}

/// Adds up the motion of one gesture and classifies it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SwipeTracker {
    dx: f32,
    dy: f32,
}

impl SwipeTracker {
    /// Adds one step of motion, in pixels.
    pub fn add(&mut self, dx: f32, dy: f32) {
        self.dx += dx;
        self.dy += dy;
    }

    /// Forgets the motion so far.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The swipe this motion makes: at least `min_distance` sideways and at
    /// least twice as far sideways as up or down.
    pub fn classify(&self, min_distance: f32) -> Option<SwipeDirection> {
        let (ax, ay) = (self.dx.abs(), self.dy.abs());
        if ax < min_distance || ax < 2.0 * ay {
            return None;
        }
        Some(if self.dx > 0.0 {
            SwipeDirection::Right
        } else {
            SwipeDirection::Left
        })
    }
}

type SwipeFn = Rc<dyn Fn(SwipeDirection, &mut Window, &mut App)>;

/// Reports horizontal swipes over its content.
#[derive(IntoElement)]
pub struct Swipe {
    id: ElementId,
    child: Option<AnyElement>,
    label: Msg,
    on_swipe: Option<SwipeFn>,
}

impl Swipe {
    /// Creates a recognizer with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            child: None,
            label: Msg::key(LABEL_KEY),
            on_swipe: None,
        }
    }

    /// Sets the content the gesture happens over.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.child = Some(child.into_any_element());
        self
    }

    /// Names the swipe area for assistive technology. The default is
    /// "Swipe area".
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = label.into();
        self
    }

    /// Runs when a swipe ends.
    pub fn on_swipe(
        mut self,
        handler: impl Fn(SwipeDirection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_swipe = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Swipe {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = Scope::new(&self.id).slot(Slot::Part("swipe"), window, cx, |_, _| {
            SwipeTracker::default()
        });
        // shortcut: the distance is a spacing token (`spacing_6` x 2), not a
        // per-device tuning; revisit when a platform reports a touch slop.
        let min = cx.theme().metrics.spacing_6 * 2.0;
        let on_swipe = self.on_swipe;
        let base = div().min_w(px(0.0));
        let el = interactive(
            base,
            Interaction {
                id: self.id,
                role: Role::Group,
                label: self.label.resolve(),
                disabled: false,
                focus: None,
                focusable: false,
            },
        )
        .on_scroll(move |event, window, cx| {
            let (dx, dy) = match event.delta {
                ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y)),
                ScrollDelta::Lines(p) | ScrollDelta::Pages(p) => {
                    (p.x * LINE_HEIGHT_PX, p.y * LINE_HEIGHT_PX)
                }
            };
            match event.touch_phase {
                TouchPhase::Started => state.update(cx, |t, _| {
                    t.reset();
                    t.add(dx, dy);
                }),
                TouchPhase::Moved => state.update(cx, |t, _| t.add(dx, dy)),
                TouchPhase::Cancelled => state.update(cx, |t, _| t.reset()),
                TouchPhase::Ended => {
                    let swipe = state.update(cx, |t, _| {
                        t.add(dx, dy);
                        let swipe = t.classify(min);
                        t.reset();
                        swipe
                    });
                    if let (Some(dir), Some(handler)) = (swipe, &on_swipe) {
                        handler(dir, window, cx);
                    }
                }
            }
        });
        el.children(self.child)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracker(dx: f32, dy: f32) -> SwipeTracker {
        let mut t = SwipeTracker::default();
        t.add(dx, dy);
        t
    }

    #[test]
    fn a_long_sideways_motion_is_a_swipe() {
        assert_eq!(
            tracker(80.0, 10.0).classify(48.0),
            Some(SwipeDirection::Right)
        );
        assert_eq!(
            tracker(-80.0, -10.0).classify(48.0),
            Some(SwipeDirection::Left)
        );
    }

    #[test]
    fn short_or_vertical_motion_is_ignored() {
        assert_eq!(tracker(30.0, 0.0).classify(48.0), None);
        assert_eq!(tracker(80.0, 60.0).classify(48.0), None);
        assert_eq!(tracker(10.0, 200.0).classify(48.0), None);
    }

    #[test]
    fn steps_add_up_and_reset_clears() {
        let mut t = SwipeTracker::default();
        t.add(30.0, 0.0);
        t.add(30.0, 2.0);
        assert_eq!(t.classify(48.0), Some(SwipeDirection::Right));
        t.reset();
        assert_eq!(t.classify(48.0), None);
    }
}
