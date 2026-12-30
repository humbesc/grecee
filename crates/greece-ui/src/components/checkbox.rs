//! Controlled checkbox primitive.

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    App, ElementId, FocusHandle, Role, SharedString, StyleRefinement, Toggled, Window, div, px,
};

use crate::theme::ThemeContextExt as _;

use super::style::{StateStyle, apply_state_style};

/// A controlled checkbox.
///
/// Clicking reports `!checked` through `on_change`; the application owns the
/// state and decides whether to update it.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    checked: bool,
    label: Option<SharedString>,
    aria_label: Option<SharedString>,
    disabled: bool,
    focus_handle: Option<FocusHandle>,
    style: StateStyle,
    on_change: Option<Rc<dyn Fn(bool, &mut Window, &mut App)>>,
}

impl Checkbox {
    /// Creates a checkbox with a stable id and controlled checked state.
    pub fn new(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            id: id.into(),
            checked,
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

    /// Sets whether the checkbox is disabled.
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

    /// Reports the next checked value.
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Alias for [`Checkbox::on_change`].
    pub fn on_toggle(self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change(handler)
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let box_size = px(metrics.font_size_lg);
        let aria_label = self
            .aria_label
            .or_else(|| self.label.clone())
            .unwrap_or_else(|| SharedString::from(self.id.to_string()));
        let accessibility_id = self.id.to_string();
        let checked = self.checked;
        let disabled = self.disabled;
        let box_id = ElementId::NamedChild(Arc::new(self.id.clone()), "checkbox-box".into());

        let box_style = StateStyle::new()
            .default(
                StyleRefinement::default()
                    .size(box_size)
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(px(metrics.radius_sm))
                    .border(px(metrics.border_width))
                    .border_color(if checked { theme.accent } else { theme.border })
                    .bg(if checked { theme.accent } else { theme.surface })
                    .text_size(px(metrics.font_size_sm))
                    .text_color(theme.accent_foreground),
            )
            .hover(StyleRefinement::default().border_color(theme.border_focused))
            .pressed(StyleRefinement::default().bg(theme.surface_active))
            .disabled(
                StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .border_color(theme.border)
                    .text_color(theme.text_disabled),
            );
        let state_style = box_style.overlay(&self.style);

        let mut element = div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_2))
            .cursor_pointer()
            .role(Role::CheckBox)
            .aria_label(aria_label)
            .aria_toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            });

        if let Some(focus_handle) = &self.focus_handle {
            element = element.track_focus(focus_handle);
        } else if !disabled {
            element = element.focusable().tab_stop(true);
        }

        if disabled {
            element = element.aria_disabled(true);
        } else if let Some(on_change) = self.on_change {
            let next = !checked;
            element = element.on_click(move |_event, window, cx| {
                on_change(next, window, cx);
            });
        }

        let mut checkbox = div().id(box_id);
        checkbox = apply_state_style(checkbox, &state_style, disabled);
        if checked {
            checkbox = checkbox.child("✓");
        }

        element = element.child(checkbox);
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

/// Convenience constructor for a controlled [`Checkbox`].
pub fn checkbox(id: impl Into<ElementId>, checked: bool) -> Checkbox {
    Checkbox::new(id, checked)
}
