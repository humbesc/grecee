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
    AnyElement, App, ElementId, MouseButton, Pixels, Point, Window, anchored, deferred, div, point,
};

use super::menu::{Menu, MenuEntry, MenuItem};
use crate::blocks::behavior::Placement;
use crate::blocks::behavior::{BoundsProbe, Dismiss};
use crate::blocks::levels::{FocusClaim, Host, OverlayData};
use crate::blocks::{Scope, Slot};
use crate::blocks::visual::Layer;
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

/// The host adds the placement gap to a window point; start that far before
/// the wanted origin so the menu lands exactly on it.
fn host_point(origin: Point<Pixels>, gap: Pixels) -> Point<Pixels> {
    point(origin.x, origin.y - gap)
}

impl RenderOnce for Popup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, target, entries, label, on_close, close_on_leave } = self;
        let gap = gpui::px(cx.theme().metrics.spacing_1);
        let scope = Scope::new(&id);
        let at_cell = scope.slot(Slot::Part("popup-at"), window, cx, |_, _| None::<Point<Pixels>>);
        let probe = BoundsProbe::new();

        let mut overlay = OverlayData::new(id.clone());
        // Menu owns Escape and picks, the shield below owns outside clicks.
        overlay.dismiss = Dismiss { escape: false, outside: false, scrim: false, exclude: None };
        overlay.focus = FocusClaim::FirstItem;
        overlay.surface = Layer::Clear;
        let at = *at_cell.read(cx);
        overlay.host = Host::Anchored { placement: Placement::BottomStart, at };
        let handle = overlay.state(window, cx);

        let (down, keys, close_at) = (at_cell.clone(), at_cell, handle.clone());
        let bounds = probe.clone();
        let (open_down, open_keys) = (handle.clone(), handle.clone());
        let trigger = div()
            .relative()
            .child(probe.element())
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                let at = host_point(origin(event.position, gap), gap);
                down.update(cx, |s, _| *s = Some(at));
                open_down.open(cx);
                window.refresh();
            })
            .on_key_down(move |event, window, cx| {
                let k = &event.keystroke;
                if is_menu_key(&k.key, k.modifiers.shift) {
                    let b = bounds.get();
                    let at = host_point(point(b.origin.x, b.origin.y + b.size.height), gap);
                    keys.update(cx, |s, _| *s = Some(at));
                    open_keys.open(cx);
                    cx.stop_propagation();
                    window.refresh();
                }
            })
            .children(target);

        let close = move |window: &mut Window, cx: &mut App| {
            close_at.close(cx);
            if let Some(on_close) = &on_close {
                on_close(window, cx);
            }
            window.refresh();
        };
        let (menu_close, shield_close) = (close.clone(), close);
        let mut menu = Menu::new((id.clone(), "menu"))
            .autofocus(true)
            .close_on_leave(close_on_leave)
            // The shield below already closes on an outside click.
            .close_on_outside_click(false)
            .occlude(true)
            .on_close(menu_close);
        if let Some(label) = label {
            menu = menu.aria_label(label);
        }
        for entry in entries {
            menu = menu.entry(entry);
        }
        let trigger = if handle.is_open(cx) {
            // While the popup is open, a transparent layer over the whole
            // window takes the wheel and clicks, so nothing behind it scrolls
            // away from under the anchored menu (`occlude` also hides the
            // scroll areas behind it from the hit test). Any click on it,
            // which is any click outside the menu, closes the popup. It is
            // drawn before the surface, so the menu stays above it.
            let size = window.viewport_size();
            trigger.child(deferred(anchored().position(point(Pixels::ZERO, Pixels::ZERO)).child(
                div()
                    .id((id.clone(), "shield"))
                    .w(size.width)
                    .h(size.height)
                    .occlude()
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .on_any_mouse_down(move |_, window, cx| {
                        cx.stop_propagation();
                        shield_close(window, cx)
                    }),
            )))
        } else {
            trigger
        };
        overlay.host(Some(trigger.into_any_element()), menu.into_any_element(), window, cx)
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
