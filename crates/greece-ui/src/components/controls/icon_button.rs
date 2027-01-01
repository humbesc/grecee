//! Icon-only accessible button.
//!
//! Responsibility: a thin, source-compatible wrapper that builds a ghost
//! [`Button`] with one icon and a required accessible name. All drawing and
//! state styling live in `button.rs`.
//!
//! Keyboard: as [`Button`].
//!
//! ```ignore
//! IconButton::new("nav-home", "icons/home.svg", "Home").on_click(|_, _, _| {});
//! ```

use gpui::prelude::*;
use gpui::{ClickEvent, ElementId, FocusHandle, Hsla, Pixels, Window};

use super::button::{Button, ButtonVariant};
use crate::Block;
use crate::blocks::{Frame, Size};
use crate::components::{IconSource, StateStyle};
use crate::msg::Msg;

/// A button whose visible content is one icon and whose accessible name is
/// supplied by the caller.
#[derive(IntoElement, Block)]
#[block(level = Pressable, via = button)]
pub struct IconButton {
    button: Button,
}

impl IconButton {
    /// Creates an icon button with a stable id, icon, and accessible label.
    /// A `&'static str` is a message key; a `String` is literal text. Add [`IconButton::tooltip`] to show it on hover.
    pub fn new(
        id: impl Into<ElementId>,
        icon: impl Into<IconSource>,
        aria_label: impl Into<Msg>,
    ) -> Self {
        let label: Msg = aria_label.into();
        Self {
            button: Button::bare(id)
                .variant(ButtonVariant::Ghost)
                .icon(icon)
                .aria_label(label),
        }
    }

    /// Creates an icon button whose name and tooltip are a message.
    pub fn msg(
        id: impl Into<ElementId>,
        icon: impl Into<IconSource>,
        label: impl Into<Msg>,
    ) -> Self {
        Self {
            button: Button::bare(id)
                .variant(ButtonVariant::Ghost)
                .icon(icon)
                .tooltip(label),
        }
    }

    /// Sets the button side. The icon keeps its own size.
    pub fn size(mut self, size: Pixels) -> Self {
        self.button = self.button.extent(size);
        self
    }

    /// Sets the control size.
    pub fn control_size(mut self, size: Size) -> Self {
        self.button = Frame::size(self.button, size);
        self
    }

    /// Sets the visual variant. The default is ghost.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.button = self.button.variant(variant);
        self
    }

    /// Sets a custom icon color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.button = self.button.text_color(color);
        self
    }

    /// Marks the button as on or off.
    pub fn toggled(mut self, on: bool) -> Self {
        self.button = self.button.toggled(on);
        self
    }

    /// Shows a tooltip on hover.
    pub fn tooltip(mut self, message: impl Into<Msg>) -> Self {
        self.button = self.button.tooltip(message);
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.disabled(disabled);
        self
    }

    /// Tracks a caller-owned focus handle.
    pub fn focus_handle(mut self, focus_handle: &FocusHandle) -> Self {
        self.button = self.button.focus_handle(focus_handle);
        self
    }

    /// Overrides the accessible name.
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.button = self.button.aria_label(label);
        self
    }

    /// Adds semantic state styling on top of the active theme.
    pub fn style(mut self, style: impl Into<StateStyle>) -> Self {
        self.button = self.button.style(style);
        self
    }

    /// Registers a click handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.button = self.button.on_click(handler);
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, _window: &mut Window, _cx: &mut gpui::App) -> impl IntoElement {
        self.button
    }
}

/// Convenience constructor for an icon-only button.
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: impl Into<IconSource>,
    aria_label: impl Into<Msg>,
) -> IconButton {
    IconButton::new(id, icon, aria_label)
}
