//! A trigger that reports a long press and can continue into a drag onto a
//! menu item.
//!
//! Responsibility: recognize "pressed and held without moving" for the mouse
//! (a timer) and for touch (gpui's `LongPressEvent`), report it, keep
//! reporting where the pointer goes while it is still held, and report the
//! release. With [`LongPress::item`] it also opens a [`Menu`] at the press, so
//! the gesture "hold, slide onto a row, let go" can pick a row.
//!
//! Keyboard: a long press has no key. The context-menu key or Shift+F10
//! opens the same menu under the target, as [`Popup`](crate::Popup) does.
//!
//! Picking a row on release needs a hook in `Menu` (see [`row_at`] and the
//! request in the group docs): until `Menu` has it, the menu stays open after
//! the release and the row is picked by a click.
//!
//! ```ignore
//! LongPress::new("card")
//!     .item(MenuItem::new("share", "card-share"))
//!     .on_long_press(|at, _, _| {})
//!     .child(card)
//! ```

use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ElementId, LongPressEvent, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, TouchPhase, Window, anchored, canvas, deferred, div, point, px,
};

use super::super::overlay::{Menu, MenuEntry, MenuItem};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// How long a press must be held, as in gpui's own touch tuning.
pub const LONG_PRESS_DURATION: Duration = Duration::from_millis(500);
/// How far a press may wander before it stops being a long press.
pub const LONG_PRESS_SLOP: f32 = 8.0;

/// Follows one press from down to up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PressTracker {
    down: Option<Point<Pixels>>,
    generation: u64,
    fired: bool,
}

impl PressTracker {
    /// A press began at `at`. Returns the number that identifies it.
    pub fn begin(&mut self, at: Point<Pixels>) -> u64 {
        self.generation += 1;
        self.down = Some(at);
        self.fired = false;
        self.generation
    }

    /// The pointer moved to `to`. A press that wanders more than `slop`
    /// before it fired is dropped. Returns whether the press is still live.
    pub fn moved(&mut self, to: Point<Pixels>, slop: f32) -> bool {
        let Some(from) = self.down else { return false };
        if !self.fired {
            let (dx, dy) = (f32::from(to.x - from.x), f32::from(to.y - from.y));
            if dx.hypot(dy) > slop {
                self.down = None;
            }
        }
        self.down.is_some()
    }

    /// The hold time of press `generation` passed. True once, and only if
    /// that press is still down and still.
    pub fn fire(&mut self, generation: u64) -> bool {
        let ok = self.down.is_some() && self.generation == generation && !self.fired;
        self.fired |= ok;
        ok
    }

    /// The press ended. Returns whether it had fired (so it is a release of
    /// a long press, not of a plain click).
    pub fn end(&mut self) -> bool {
        let fired = self.fired && self.down.is_some();
        self.down = None;
        self.fired = false;
        fired
    }

    /// Whether the long press fired and is still held.
    pub fn held(&self) -> bool {
        self.fired && self.down.is_some()
    }
}

/// The index of the row whose bounds contain `pointer`. The piece of the
/// "drag onto a menu item" gesture that `Menu` needs: given its rows' bounds
/// it can highlight and pick the row under a held pointer.
pub fn row_at(rows: &[Bounds<Pixels>], pointer: Point<Pixels>) -> Option<usize> {
    rows.iter().position(|b| b.contains(&pointer))
}

type PointFn = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

#[derive(Default)]
struct PressState {
    tracker: PressTracker,
    /// Where the menu opened, while it is open.
    open: Option<Point<Pixels>>,
}

/// Reports a long press, the pointer while held, and the release.
#[derive(IntoElement)]
pub struct LongPress {
    id: ElementId,
    child: Option<AnyElement>,
    entries: Vec<MenuEntry>,
    label: Option<Msg>,
    duration: Duration,
    on_long_press: Option<PointFn>,
    on_drag: Option<PointFn>,
    on_release: Option<PointFn>,
}

impl LongPress {
    /// Creates a trigger with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            child: None,
            entries: Vec::new(),
            label: None,
            duration: LONG_PRESS_DURATION,
            on_long_press: None,
            on_drag: None,
            on_release: None,
        }
    }

    /// Sets the content that can be pressed.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.child = Some(child.into_any_element());
        self
    }

    /// Adds a menu row; the long press then opens the menu at the press.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(MenuEntry::Item(item));
        self
    }

    /// Adds a hairline to the menu.
    pub fn separator(mut self) -> Self {
        self.entries.push(MenuEntry::Separator);
        self
    }

    /// Names the menu for assistive technology.
    pub fn menu_label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Changes how long the press must be held.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Runs once when the hold time passes, with the press position.
    pub fn on_long_press(
        mut self,
        handler: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_long_press = Some(Rc::new(handler));
        self
    }

    /// Runs as the held pointer moves after the long press fired.
    pub fn on_drag(
        mut self,
        handler: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_drag = Some(Rc::new(handler));
        self
    }

    /// Runs when the pointer is released after the long press fired.
    pub fn on_release(
        mut self,
        handler: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_release = Some(Rc::new(handler));
        self
    }
}

type StateHandle = gpui::Entity<PressState>;

/// The hold time passed (or the platform recognized a touch long press).
fn fire(
    state: &StateHandle,
    at: Point<Pixels>,
    has_menu: bool,
    on_long_press: &Option<PointFn>,
    window: &mut Window,
    cx: &mut App,
) {
    state.update(cx, |s, _| {
        if has_menu {
            s.open = Some(at);
        }
    });
    if let Some(handler) = on_long_press {
        handler(at, window, cx);
    }
    window.refresh();
}

impl RenderOnce for LongPress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            window.use_keyed_state((self.id.clone(), "press"), cx, |_, _| PressState::default());
        let gap = cx.theme().metrics.spacing_1;
        let open = state.read(cx).open;
        let has_menu = !self.entries.is_empty();
        let duration = self.duration;
        let (on_long_press, on_drag, on_release) =
            (self.on_long_press, self.on_drag, self.on_release);

        let down_state = state.clone();
        let down_cb = on_long_press.clone();
        let down = move |event: &gpui::MouseDownEvent, window: &mut Window, cx: &mut App| {
            let at = event.position;
            let generation = down_state.update(cx, |s, _| s.tracker.begin(at));
            let (state, cb) = (down_state.clone(), down_cb.clone());
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor().timer(duration).await;
                    cx.update(|window, cx| {
                        if state.update(cx, |s, _| s.tracker.fire(generation)) {
                            fire(&state, at, has_menu, &cb, window, cx);
                        }
                    })
                    .ok();
                })
                .detach();
        };

        let (listen, listen_cb) = (state.clone(), on_long_press.clone());
        let (drag_cb, release_cb) = (on_drag.clone(), on_release.clone());
        let listener = canvas(
            |bounds, _, _| bounds,
            move |bounds, _, window, _| {
                // Touch: the platform recognizes the long press for us.
                let (s, cb, drag, release) = (
                    listen.clone(),
                    listen_cb.clone(),
                    drag_cb.clone(),
                    release_cb.clone(),
                );
                window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    match event.phase {
                        TouchPhase::Started if bounds.contains(&event.start_position) => {
                            s.update(cx, |s, _| {
                                let g = s.tracker.begin(event.start_position);
                                s.tracker.fire(g);
                            });
                            fire(&s, event.position, has_menu, &cb, window, cx);
                        }
                        TouchPhase::Moved if s.read(cx).tracker.held() => {
                            if let Some(drag) = &drag {
                                drag(event.position, window, cx);
                            }
                        }
                        TouchPhase::Ended | TouchPhase::Cancelled
                            if s.update(cx, |s, _| s.tracker.end()) =>
                        {
                            if let Some(release) = &release {
                                release(event.position, window, cx);
                            }
                        }
                        _ => {}
                    }
                });
                // Mouse: follow the held pointer wherever it goes, even onto
                // the menu that opened under it.
                let (s, drag) = (listen.clone(), drag_cb.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    if s.update(cx, |s, _| s.tracker.moved(event.position, LONG_PRESS_SLOP))
                        && s.read(cx).tracker.held()
                        && let Some(drag) = &drag
                    {
                        drag(event.position, window, cx);
                    }
                });
                let (s, release) = (listen.clone(), release_cb.clone());
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase.bubble()
                        && event.button == MouseButton::Left
                        && s.update(cx, |s, _| s.tracker.end())
                        && let Some(release) = &release
                    {
                        release(event.position, window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_full();

        let mut root = div()
            .id(self.id.clone())
            .relative()
            .child(listener)
            .on_mouse_down(MouseButton::Left, down)
            .children(self.child);

        if let Some(at) = open {
            let close_state = state.clone();
            let close = move |window: &mut Window, cx: &mut App| {
                close_state.update(cx, |s, _| s.open = None);
                window.refresh();
            };
            let (menu_close, out_close) = (close.clone(), close);
            let mut menu = Menu::new((self.id.clone(), "menu"))
                .autofocus(true)
                .on_close(menu_close);
            if let Some(label) = self.label {
                menu = menu.aria_label(label);
            }
            for entry in self.entries {
                menu = menu.entry(entry);
            }
            root = root.child(deferred(
                anchored()
                    .position(point(at.x + px(gap), at.y + px(gap)))
                    .snap_to_window_with_margin(px(cx.theme().metrics.spacing_2))
                    .child(
                        div()
                            .on_mouse_down_out(move |_, window, cx| out_close(window, cx))
                            .child(menu),
                    ),
            ));
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn a_still_press_fires_once() {
        let mut t = PressTracker::default();
        let g = t.begin(point(px(10.0), px(10.0)));
        assert!(t.fire(g));
        assert!(!t.fire(g));
        assert!(t.held());
        assert!(t.end());
        assert!(!t.held());
    }

    #[test]
    fn a_press_that_wanders_never_fires() {
        let mut t = PressTracker::default();
        let g = t.begin(point(px(0.0), px(0.0)));
        assert!(!t.moved(point(px(20.0), px(0.0)), 8.0));
        assert!(!t.fire(g));
        assert!(!t.end());
    }

    #[test]
    fn small_wobble_is_allowed_and_a_fired_press_may_travel() {
        let mut t = PressTracker::default();
        let g = t.begin(point(px(0.0), px(0.0)));
        assert!(t.moved(point(px(3.0), px(4.0)), 8.0));
        assert!(t.fire(g));
        assert!(t.moved(point(px(200.0), px(90.0)), 8.0));
        assert!(t.held());
    }

    #[test]
    fn an_old_timer_does_not_fire_a_newer_press() {
        let mut t = PressTracker::default();
        let old = t.begin(point(px(0.0), px(0.0)));
        t.end();
        let _new = t.begin(point(px(0.0), px(0.0)));
        assert!(!t.fire(old));
    }

    #[test]
    fn row_at_finds_the_row_under_the_pointer() {
        let rows: Vec<_> = (0..3)
            .map(|i| {
                Bounds::new(
                    point(px(0.0), px(i as f32 * 20.0)),
                    size(px(100.0), px(20.0)),
                )
            })
            .collect();
        assert_eq!(row_at(&rows, point(px(5.0), px(45.0))), Some(2));
        assert_eq!(row_at(&rows, point(px(150.0), px(5.0))), None);
    }
}
