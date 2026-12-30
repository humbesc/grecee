//! Controlled switch primitive.

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    App, ElementId, FocusHandle, Role, SharedString, StyleRefinement, Toggled, Window, div, px,
};

use crate::theme::ThemeContextExt as _;

use super::style::{StateStyle, apply_state_style};

/// A controlled on/off switch.
///
/// Clicking reports `!on` through `on_change`; the application updates state.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    on: bool,
    label: Option<SharedString>,
    aria_label: Option<SharedString>,
    disabled: bool,
    focus_handle: Option<FocusHandle>,
    style: StateStyle,
    on_change: Option<Rc<dyn Fn(bool, &mut Window, &mut App)>>,
}

impl Switch {
    /// Creates a switch with a stable id and controlled on/off state.
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            id: id.into(),
            on,
            label: None,
            aria_label: None,
            disabled: false,
            focus_handle: None,
            style: StateStyle::new(),
            on_change: None,
        }
    }

    /// Sets a visible and accessible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Overrides the accessible name.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Sets whether the switch is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Tracks a caller-owned focus handle.
    pub fn focus_handle(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    /// Adds semantic state styling on top of the active theme.
    pub fn style(mut self, style: impl Into<StateStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// Reports the next on/off value.
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Alias for [`Switch::on_change`].
    pub fn on_toggle(self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change(handler)
    }
}

impl RenderOnce for Switch {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let track_height = px(metrics.control_height_sm);
        let track_width = px(metrics.control_height_sm * 2.0);
        let thumb_size = px(metrics.control_height_sm - metrics.border_width * 2.0);
        let aria_label = self
            .aria_label
            .or_else(|| self.label.clone())
            .unwrap_or_else(|| SharedString::from(self.id.to_string()));
        let accessibility_id = self.id.to_string();
        let on = self.on;
        let disabled = self.disabled;
        let track_id = ElementId::NamedChild(Arc::new(self.id.clone()), "switch-track".into());

        let track_style = StateStyle::new()
            .default(
                StyleRefinement::default()
                    .w(track_width)
                    .h(track_height)
                    .flex_none()
                    .items_center()
                    .rounded(px(metrics.radius_full))
                    .border(px(metrics.border_width))
                    .border_color(if on { theme.accent } else { theme.border })
                    .bg(if on {
                        theme.accent
                    } else {
                        theme.surface_active
                    }),
            )
            .hover(StyleRefinement::default().border_color(theme.border_focused))
            .pressed(StyleRefinement::default().bg(theme.surface_active))
            .disabled(
                StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .border_color(theme.border),
            );
        let state_style = track_style.overlay(&self.style);

        let mut element = div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_2))
            .cursor_pointer()
            .role(Role::Switch)
            .aria_label(aria_label)
            .aria_toggled(if on { Toggled::True } else { Toggled::False });

        if let Some(focus_handle) = &self.focus_handle {
            element = element.track_focus(focus_handle);
        } else if !disabled {
            element = element.focusable().tab_stop(true);
        }

        if disabled {
            element = element.aria_disabled(true);
        } else if let Some(on_change) = self.on_change {
            let next = !on;
            element = element.on_click(move |_event, window, cx| {
                on_change(next, window, cx);
            });
        }

        let mut track = div().id(track_id);
        track = apply_state_style(track, &state_style, disabled);
        let thumb_inset = px(metrics.spacing_0);
        let thumb_offset = px(metrics.border_width);
        track = track.child(
            div()
                .size(thumb_size)
                .mt(thumb_inset)
                .ml(if on {
                    track_width - thumb_size - thumb_offset * 2.0
                } else {
                    thumb_offset
                })
                .rounded(px(metrics.radius_full))
                .bg(if disabled {
                    theme.text_disabled
                } else {
                    theme.accent_foreground
                }),
        );

        element = element.child(track);
        if let Some(label) = self.label {
            element = element.child(
                div()
                    .text_color(if disabled {
                        theme.text_disabled
                    } else {
                        theme.text_primary
                    })
                    .text_size(px(metrics.font_size_md))
                    .child(label),
            );
        }

        element
    }
}

/// Convenience constructor for a controlled [`Switch`].
pub fn switch(id: impl Into<ElementId>, on: bool) -> Switch {
    Switch::new(id, on)
}
