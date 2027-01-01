//! Controlled checkbox primitive.

use gpui::prelude::*;
use gpui::{App, ElementId, Role, SharedString, StyleRefinement, Window, px};

use super::toggle::Toggle;
use crate::components::style::StateStyle;
use crate::interactive::props;

/// A controlled checkbox.
///
/// Clicking reports `!checked` through `on_change`; the application owns the
/// state and decides whether to update it.
#[derive(IntoElement)]
pub struct Checkbox {
    checked: bool,
    toggle: Toggle,
}

impl Checkbox {
    /// Creates a checkbox with a stable id and controlled checked state.
    pub fn new(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            checked,
            toggle: Toggle::new(id, Role::CheckBox, checked),
        }
    }

    props!(delegate toggle);

    /// Sets a visible and accessible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.toggle = self.toggle.label(label);
        self
    }

    /// Reports the next checked value.
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.toggle = self.toggle.on_change(handler);
        self
    }

    /// Alias for [`Checkbox::on_change`].
    pub fn on_toggle(self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change(handler)
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        use crate::theme::ThemeContextExt as _;
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let checked = self.checked;
        let box_style = StateStyle::new()
            .default(
                StyleRefinement::default()
                    .size(px(metrics.font_size_lg))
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
        self.toggle.render(
            "checkbox-box",
            box_style,
            move |mark, _theme, _disabled| if checked { mark.child("✓") } else { mark },
            cx,
        )
    }
}

/// Convenience constructor for a controlled [`Checkbox`].
pub fn checkbox(id: impl Into<ElementId>, checked: bool) -> Checkbox {
    Checkbox::new(id, checked)
}
