//! A button that opens a menu of choices and shows the current one.
//!
//! Responsibility: give [`Dropdown`] the look and wording of a button: a
//! caption message followed by the chosen option. Opening, choosing and
//! keyboard handling all belong to `Dropdown`, so both behave the same.
//!
//! Layer: the trigger sits on its surface; the list is on the `popover` layer.
//! Keyboard: the same as [`Dropdown`].
//!
//! ```ignore
//! MenuButton::new("sort", "demo-sort-by", Some(0))
//!     .option("demo-name")
//!     .option("demo-date")
//!     .on_change(|index, _window, _cx| { /* store `index` */ });
//! ```

use gpui::prelude::*;
use gpui::{App, ElementId, Window};
use greece_macros::Block;

use super::Dropdown;
use crate::blocks::behavior::Placement;
use crate::blocks::Control as _;
use crate::msg::Msg;

/// A controlled picker drawn as a button. Use [`Dropdown`] for a form field.
#[derive(IntoElement, Block)]
#[block(level = Overlay, via = inner)]
pub struct MenuButton {
    inner: Dropdown,
}

impl MenuButton {
    /// Creates a picker. `caption` is shown before the value and names the button.
    pub fn new(id: impl Into<ElementId>, caption: impl Into<Msg>, selected: Option<usize>) -> Self {
        Self {
            inner: Dropdown::new(id, selected).captioned(caption),
        }
    }

    /// Adds a choice. A `&'static str` is an i18n key.
    pub fn option(mut self, label: impl Into<Msg>) -> Self {
        self.inner = self.inner.option(label);
        self
    }

    /// Adds a choice that cannot be picked.
    pub fn disabled_option(mut self, label: impl Into<Msg>) -> Self {
        self.inner = self.inner.disabled_option(label);
        self
    }

    /// Sets what the button shows while nothing valid is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<Msg>) -> Self {
        self.inner = self.inner.placeholder(placeholder);
        self
    }

    /// Closes the open list when the pointer leaves it. On by default.
    pub fn close_on_leave(mut self, close: bool) -> Self {
        self.inner = self.inner.close_on_leave(close);
        self
    }

    /// Caps the button's width; a longer chosen label is cut with an ellipsis.
    pub fn max_width(mut self, width: impl Into<gpui::Pixels>) -> Self {
        self.inner = self.inner.max_width(width);
        self
    }

    /// Sets the side the menu opens on. It flips when it does not fit.
    pub fn placement(mut self, placement: Placement) -> Self {
        self.inner = self.inner.placement(placement);
        self
    }

    /// Sets whether the button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.inner = self.inner.disabled(disabled);
        self
    }

    /// Reports the index of the choice the user picked.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.inner = self.inner.on_change(handler);
        self
    }
}

impl RenderOnce for MenuButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.inner.render(window, cx)
    }
}
