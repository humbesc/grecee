//! A floating list opened at the pointer, the host of a context menu.
//!
//! Responsibility: open a [`Menu`] where the user pressed the secondary
//! button (or pressed the context-menu key) on a target, and close it again.
//! The menu's rows and keys are [`Menu`]'s business.
//!
//! The menu opens a small gap away from the pointer, so the row under the
//! pointer is never the one the user is about to pick. A row is picked by a
//! full click, never by the release that ends the gesture that opened it.
//!
//! Keyboard: the context-menu key or Shift+F10 on a focused target opens the
//! menu under the target. Then the keys of [`Menu`] apply. Escape closes it.
//!
//! ```ignore
//! Popup::new("row-menu")
//!     .target(div().child("Right-click me"))
//!     .item(MenuItem::new("rename", "menu-rename"))
//!     .separator()
//!     .item(MenuItem::new("delete", "menu-delete").destructive(true))
//! ```

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ElementId, MouseButton, Pixels, Point, Window, anchored, canvas,
    deferred, div, point,
};
use std::cell::Cell;

use super::menu::{Menu, MenuEntry, MenuItem};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

type Callback = Rc<dyn Fn(&mut Window, &mut App)>;

/// A context menu host.
#[derive(IntoElement)]
pub struct Popup {
    id: ElementId,
    target: Option<AnyElement>,
    entries: Vec<MenuEntry>,
    label: Option<Msg>,
    on_close: Option<Callback>,
    close_on_leave: bool,
}

impl Popup {
    /// Creates a popup host with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            target: None,
            entries: Vec::new(),
            label: None,
            on_close: None,
            close_on_leave: false,
        }
    }

    /// Closes the menu when the pointer leaves it (see [`Menu::close_on_leave`]).
    pub fn close_on_leave(mut self, close: bool) -> Self {
        self.close_on_leave = close;
        self
    }

    /// Sets the element that opens the menu.
    pub fn target(mut self, target: impl IntoElement) -> Self {
        self.target = Some(target.into_any_element());
        self
    }

    /// Adds a row to the menu.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(MenuEntry::Item(item));
        self
    }

    /// Adds a hairline to the menu.
    pub fn separator(mut self) -> Self {
        self.entries.push(MenuEntry::Separator);
        self
    }

    /// Adds a caption to the menu.
    pub fn heading(mut self, heading: impl Into<Msg>) -> Self {
        self.entries.push(MenuEntry::Heading(heading.into()));
        self
    }

    /// Overrides the accessible name of the menu.
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Runs after the menu closed, whether by a pick, Escape or an outside click.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

/// Where the menu's top-left corner goes for a press at `pointer`: a `gap`
/// right and down, so the pointer is outside the first row.
fn origin(pointer: Point<Pixels>, gap: Pixels) -> Point<Pixels> {
    point(pointer.x + gap, pointer.y + gap)
}

/// Whether a key press asks for the context menu.
fn is_menu_key(key: &str, shift: bool) -> bool {
    key == "menu" || (shift && key == "f10")
}

#[derive(Default)]
struct PopupState {
    at: Option<Point<Pixels>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl RenderOnce for Popup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state((self.id.clone(), "popup-state"), cx, |_, _| {
            PopupState::default()
        });
        let gap = gpui::px(cx.theme().metrics.spacing_1);
        let (at, bounds) = {
            let s = state.read(cx);
            (s.at, s.bounds.clone())
        };
        let capture = bounds.clone();
        let (down, keys, close_state) = (state.clone(), state.clone(), state.clone());
        let on_close = self.on_close.clone();

        let mut root = div()
            .id(self.id.clone())
            .relative()
            .child(
                canvas(move |b, _, _| capture.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                let at = origin(event.position, gap);
                down.update(cx, |s, _| s.at = Some(at));
                window.refresh();
            })
            .on_key_down(move |event, window, cx| {
                let k = &event.keystroke;
                if is_menu_key(&k.key, k.modifiers.shift) {
                    let b = bounds.get();
                    let at = point(b.origin.x, b.origin.y + b.size.height);
                    keys.update(cx, |s, _| s.at = Some(at));
                    cx.stop_propagation();
                    window.refresh();
                }
            })
            .children(self.target);

        if let Some(at) = at {
            let close = {
                let close_state = close_state.clone();
                move |window: &mut Window, cx: &mut App| {
                    close_state.update(cx, |s, _| s.at = None);
                    if let Some(on_close) = &on_close {
                        on_close(window, cx);
                    }
                    window.refresh();
                }
            };
            let (menu_close, shield_close) = (close.clone(), close);
            let mut menu = Menu::new((self.id.clone(), "menu"))
                .autofocus(true)
                .close_on_leave(self.close_on_leave)
                // The shield below already closes on an outside click.
                .close_on_outside_click(false)
                .occlude(true)
                .on_close(menu_close);
            if let Some(label) = self.label {
                menu = menu.aria_label(label);
            }
            for entry in self.entries {
                menu = menu.entry(entry);
            }
            // While the popup is open, a transparent layer over the whole
            // window takes the wheel and clicks, so nothing behind it scrolls
            // away from under the anchored menu (`occlude` also hides the
            // scroll areas behind it from the hit test). Any click on it,
            // which is any click outside the menu, closes the popup.
            let size = window.viewport_size();
            root = root.child(
                deferred(
                    anchored().position(point(Pixels::ZERO, Pixels::ZERO)).child(
                        div()
                            .id((self.id.clone(), "shield"))
                            .w(size.width)
                            .h(size.height)
                            .occlude()
                            .on_scroll(|_, _, cx| cx.stop_propagation())
                            .on_any_mouse_down(move |_, window, cx| {
                                cx.stop_propagation();
                                shield_close(window, cx)
                            }),
                    ),
                )
                .with_priority(1),
            );
            root = root.child(deferred(
                anchored()
                    .position(at)
                    .snap_to_window_with_margin(gpui::px(cx.theme().metrics.spacing_2))
                    .child(menu),
            )
            .with_priority(2));
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn menu_opens_away_from_the_pointer() {
        let o = origin(point(px(100.0), px(50.0)), px(4.0));
        assert_eq!((o.x, o.y), (px(104.0), px(54.0)));
    }

    #[test]
    fn context_menu_keys() {
        assert!(is_menu_key("menu", false));
        assert!(is_menu_key("f10", true));
        assert!(!is_menu_key("f10", false));
        assert!(!is_menu_key("a", true));
    }
}
