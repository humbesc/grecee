//! Icon-only accessible button primitive.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    ClickEvent, ElementId, FocusHandle, Hsla, Role, SharedString, Stateful, StyleRefinement,
    Window, div, px,
};

use crate::theme::ThemeContextExt as _;

use super::icon::{Icon, IconSource};
use super::style::{StateStyle, apply_state_style};

/// A button whose visible content is one icon and whose accessible name is
/// supplied by the caller.
#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: IconSource,
    aria_label: SharedString,
    size: Option<gpui::Pixels>,
    color: Option<Hsla>,
    disabled: bool,
    focus_handle: Option<FocusHandle>,
    style: StateStyle,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut gpui::App)>>,
}

impl IconButton {
    /// Creates an icon button with a stable id, icon, and accessible label.
    pub fn new(
        id: impl Into<ElementId>,
        icon: impl Into<IconSource>,
        aria_label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            aria_label: aria_label.into(),
            size: None,
            color: None,
            disabled: false,
            focus_handle: None,
            style: StateStyle::new(),
            on_click: None,
        }
    }

    /// Sets the button and icon size.
    pub fn size(mut self, size: gpui::Pixels) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets a custom icon color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Tracks a caller-owned focus handle.
    pub fn focus_handle(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    /// Overrides the accessible name.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    /// Adds semantic state styling on top of the active theme.
    pub fn style(mut self, style: impl Into<StateStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// Registers a click handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, _window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let size = self.size.unwrap_or_else(|| px(metrics.control_height_md));
        let icon_size = px(metrics.font_size_lg);
        let color = self.color.unwrap_or(theme.text_primary);
        let accessibility_id = self.id.to_string();
        let base = StateStyle::new()
            .default(
                StyleRefinement::default()
                    .rounded(px(metrics.radius_md))
                    .border(px(metrics.border_width))
                    .border_color(theme.surface.alpha(0.0)),
            )
            .hover(StyleRefinement::default().bg(theme.surface_hover))
            .pressed(StyleRefinement::default().bg(theme.surface_active))
            .disabled(
                StyleRefinement::default()
                    .text_color(theme.text_disabled)
                    .border_color(theme.surface.alpha(0.0)),
            );
        let state_style = base.overlay(&self.style);

        let mut element = div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(size)
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(self.aria_label);
        if let Some(focus_handle) = &self.focus_handle {
            element = element.track_focus(focus_handle);
        } else if !self.disabled {
            element = element.focusable().tab_stop(true);
        }
        element = apply_state_style(element, &state_style, self.disabled);
        if self.disabled {
            element = element.aria_disabled(true);
        } else if let Some(on_click) = self.on_click {
            element = element.on_click(move |event, window, cx| {
                on_click(event, window, cx);
            });
        }
        element.child(Icon::new(self.icon).size(icon_size).color(color))
    }
}

/// Convenience constructor for an icon-only button.
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: impl Into<IconSource>,
    aria_label: impl Into<SharedString>,
) -> IconButton {
    IconButton::new(id, icon, aria_label)
}

#[allow(dead_code)]
fn _stateful_type_hint(_element: Stateful<gpui::Div>) {}
