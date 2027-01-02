//! A trigger that reports a long press and can continue into a drag onto a
//! menu item.
//!
//! Responsibility: recognize "pressed and held without moving" for the mouse
//! (a timer) and for touch (gpui's `LongPressEvent`), report it, keep
//! reporting where the pointer goes while it is still held, and report the
//! release. With [`LongPress::item`] it also opens a [`Menu`] at the press, so
//! the gesture "hold, slide onto a row, let go" can pick a row.
//!
//! Keyboard: a long press has no key. With a menu, the target takes focus and
//! the context-menu key or Shift+F10 opens the same menu under it, as
//! [`Popup`](crate::Popup) does. The target is a labeled group
//! ([`LongPress::label`]).
//!
//! While the press is held the menu follows the pointer
//! (`Menu::track_pointer`) and picks the row under it on release
//! (`Menu::pick_on_release`). [`row_at`] is the same hit test, kept for
//! callers that draw their own rows.
//!
//! ```ignore
//! LongPress::new("card")
//!     .item(MenuItem::new("share", "card-share"))
//!     .on_long_press(|at, _, _| {})
//!     .child(card)
//! ```

use crate::blocks::behavior::Delay;
use crate::blocks::{Scope, Slot};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ElementId, FocusHandle, LongPressEvent, MouseButton, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Role, TouchPhase, Window, canvas, div, point, px,
};

use super::super::overlay::{Menu, MenuEntry, MenuItem};
use crate::blocks::behavior::Placement;
use crate::blocks::levels::{FocusClaim, Host, OverlayData};
use crate::blocks::visual::Layer;
use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// The message key that names the target when the caller gives no label.
const LABEL_KEY: &str = "greece-interaction-long-press";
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
    /// The held pointer, for the menu to follow; `None` once released.
    pointer: Option<Point<Pixels>>,
    /// Bounds of the target, so the key can open the menu below it.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// The hold timer. A later press or a release voids the pending one.
    hold: Delay,
}

/// Reports a long press, the pointer while held, and the release.
#[derive(IntoElement)]
pub struct LongPress {
    id: ElementId,
    child: Option<AnyElement>,
    entries: Vec<MenuEntry>,
    label: Option<Msg>,
    target_label: Option<Msg>,
    focus: Option<FocusHandle>,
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
            target_label: None,
            focus: None,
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

    /// Names the target for assistive technology. The default is
    /// "Press and hold for more".
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.target_label = Some(label.into());
        self
    }

    /// Tracks a caller-owned focus handle for the target.
    pub fn focus_handle(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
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
fn fire(state: &StateHandle, at: Point<Pixels>, hooks: &Hooks, window: &mut Window, cx: &mut App) {
    state.update(cx, |s, _| {
        if hooks.has_menu {
            s.open = Some(at);
            s.pointer = Some(at);
        }
    });
    if let Some(handler) = &hooks.on_long_press {
        handler(at, window, cx);
    }
    window.refresh();
}

impl RenderOnce for LongPress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            Scope::new(&self.id).slot(Slot::Press, window, cx, |_, _| PressState::default());
        let (open, pointer) = {
            let s = state.read(cx);
            (s.open, s.pointer)
        };
        let has_menu = !self.entries.is_empty();
        let hooks = Hooks {
            has_menu,
            on_long_press: self.on_long_press,
            on_drag: self.on_drag,
            on_release: self.on_release,
        };
        let down = mouse_down(&state, self.duration, &hooks);
        let listener = listener(&state, hooks);

        let label = self.target_label.unwrap_or_else(|| Msg::key(LABEL_KEY));
        let key_state = state.clone();
        let mut root = interactive(
            div().relative(),
            Interaction {
                id: self.id.clone(),
                role: Role::Group,
                label: label.resolve(),
                disabled: false,
                focus: self.focus,
                focusable: has_menu,
            },
        )
        .child(listener)
        .on_mouse_down(MouseButton::Left, down);
        if has_menu {
            root = root.on_key_down(move |event, window, cx| {
                let k = &event.keystroke;
                if is_menu_key(&k.key, k.modifiers.shift) {
                    let at = key_state.read(cx).bounds.get();
                    let at = point(at.origin.x, at.origin.y + at.size.height);
                    key_state.update(cx, |s, _| {
                        s.open = Some(at);
                        s.pointer = None;
                    });
                    cx.stop_propagation();
                    window.refresh();
                }
            });
        }
        let root = root.children(self.child);
        let surface_label = self.label.clone().unwrap_or_else(|| Msg::key(LABEL_KEY));
        let mut overlay = OverlayData::new((self.id.clone(), "overlay"));
        overlay.disclosure.open = Some(open.is_some());
        overlay.focus = FocusClaim::FirstItem;
        // The menu paints itself and closes on Escape and outside clicks through the host.
        overlay.surface = Layer::Clear;
        overlay.label = Some(surface_label);
        let at = open.unwrap_or_default();
        overlay.host = Host::Anchored {
            placement: Placement::BottomStart,
            at: Some(point(at.x + px(cx.theme().metrics.spacing_1), at.y)),
        };
        let close_state = state.clone();
        overlay.on_dismiss = Some(Rc::new(move |_, window, cx| close(&close_state, window, cx)));
        // A new opening gets a new menu id, so no row highlight or scroll carries over.
        let generation = overlay.state(window, cx).generation(cx);
        let menu = menu(&self.id, &state, generation, pointer, self.label, self.entries);
        root.child(overlay.host(None, menu.into_any_element(), window, cx))
    }
}

/// Whether a key press asks for the context menu.
fn is_menu_key(key: &str, shift: bool) -> bool {
    key == "menu" || (shift && key == "f10")
}

/// The caller's callbacks and whether a menu is attached.
#[derive(Clone)]
struct Hooks {
    has_menu: bool,
    on_long_press: Option<PointFn>,
    on_drag: Option<PointFn>,
    on_release: Option<PointFn>,
}

/// Starts the hold timer on a mouse press.
fn mouse_down(
    state: &StateHandle,
    duration: Duration,
    hooks: &Hooks,
) -> impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static {
    let (state, hooks) = (state.clone(), hooks.clone());
    move |event, window, cx| {
        let at = event.position;
        let generation = state.update(cx, |s, _| s.tracker.begin(at));
        let (state, hooks) = (state.clone(), hooks.clone());
        let handle = window.window_handle();
        let hold = state.read(cx).hold.clone();
        hold.start(duration, cx, move |cx| {
            cx.update_window(handle, |_, window, cx| {
                if state.update(cx, |s, _| s.tracker.fire(generation)) {
                    fire(&state, at, &hooks, window, cx);
                }
            })
            .ok();
        });
    }
}

/// Keeps the held pointer in the menu's hands and reports the release.
fn finish(
    state: &StateHandle,
    hooks: &Hooks,
    at: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    if hooks.has_menu {
        state.update(cx, |s, _| s.pointer = None);
        window.refresh();
    }
    if let Some(release) = &hooks.on_release {
        release(at, window, cx);
    }
}

/// Reports the held pointer to the caller and to the menu.
fn follow(
    state: &StateHandle,
    hooks: &Hooks,
    at: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    if hooks.has_menu {
        state.update(cx, |s, _| s.pointer = Some(at));
        window.refresh();
    }
    if let Some(drag) = &hooks.on_drag {
        drag(at, window, cx);
    }
}

/// An invisible layer that records the bounds and listens for touch and for
/// the mouse after the press, wherever it goes.
fn listener(state: &StateHandle, hooks: Hooks) -> impl IntoElement {
    let state = state.clone();
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, cx| {
            state.read(cx).bounds.set(bounds);
            let (s, h) = (state.clone(), hooks.clone());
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
                        fire(&s, event.position, &h, window, cx);
                    }
                    TouchPhase::Moved if s.read(cx).tracker.held() => {
                        follow(&s, &h, event.position, window, cx);
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled
                        if s.update(cx, |s, _| s.tracker.end()) =>
                    {
                        finish(&s, &h, event.position, window, cx);
                    }
                    _ => {}
                }
            });
            // Mouse: follow the held pointer wherever it goes, even onto the
            // menu that opened under it.
            let (s, h) = (state.clone(), hooks.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() {
                    return;
                }
                if s.update(cx, |s, _| s.tracker.moved(event.position, LONG_PRESS_SLOP))
                    && s.read(cx).tracker.held()
                {
                    follow(&s, &h, event.position, window, cx);
                }
            });
            let (s, h) = (state.clone(), hooks.clone());
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase.bubble()
                    && event.button == MouseButton::Left
                    && s.update(cx, |s, _| s.tracker.end())
                {
                    finish(&s, &h, event.position, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_full()
}

/// Closes the menu and forgets the held pointer.
fn close(state: &StateHandle, window: &mut Window, cx: &mut App) {
    state.update(cx, |s, _| {
        s.open = None;
        s.pointer = None;
    });
    window.refresh();
}

/// The menu. `pointer` is the held pointer, if any: the menu highlights the row
/// under it and picks that row when it goes away.
fn menu(
    id: &ElementId,
    state: &StateHandle,
    generation: u32,
    pointer: Option<Point<Pixels>>,
    label: Option<Msg>,
    entries: Vec<MenuEntry>,
) -> Menu {
    let close_state = state.clone();
    let mut menu = Menu::new(ElementId::NamedInteger(
        format!("{id}/menu").into(),
        u64::from(generation),
    ))
    .autofocus(true)
    .track_pointer(pointer)
    .pick_on_release(true)
    // Floats over content; the host closes on an outside click.
    .occlude(true)
    .close_on_outside_click(false)
    .on_close(move |window, cx| close(&close_state, window, cx));
    if let Some(label) = label {
        menu = menu.aria_label(label);
    }
    for entry in entries {
        menu = menu.entry(entry);
    }
    menu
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
    fn a_newer_press_voids_the_pending_hold() {
        let hold = Delay::default();
        let fired = Rc::new(std::cell::RefCell::new(Vec::new()));
        let tracker = Rc::new(std::cell::RefCell::new(PressTracker::default()));
        let mut pending: Vec<Box<dyn FnOnce(&mut ())>> = Vec::new();
        for _ in 0..2 {
            let g = tracker.borrow_mut().begin(point(px(0.0), px(0.0)));
            let (tracker, fired) = (tracker.clone(), fired.clone());
            hold.start_with(
                LONG_PRESS_DURATION,
                move |_: &mut ()| {
                    if tracker.borrow_mut().fire(g) {
                        fired.borrow_mut().push(g);
                    }
                },
                |_, fire| pending.push(fire),
            );
        }
        for fire in pending {
            fire(&mut ());
        }
        assert_eq!(*fired.borrow(), [2]);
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
