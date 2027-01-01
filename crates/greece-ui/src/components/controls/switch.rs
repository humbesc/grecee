//! Controlled switch primitive.

use gpui::prelude::*;
use gpui::{App, ElementId, Role, SharedString, StyleRefinement, Window, div, px};

use super::toggle::Toggle;
use crate::components::style::StateStyle;
use crate::interactive::props;
use crate::theme::ThemeContextExt as _;

/// A controlled on/off switch.
///
/// Clicking reports `!on` through `on_change`; the application updates state.
#[derive(IntoElement)]
pub struct Switch {
    on: bool,
    toggle: Toggle,
}

impl Switch {
    /// Creates a switch with a stable id and controlled on/off state.
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            on,
            toggle: Toggle::new(id, Role::Switch, on),
        }
    }

    props!(delegate toggle);

    /// Sets a visible and accessible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.toggle = self.toggle.label(label);
        self
    }

    /// Reports the next on/off value.
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.toggle = self.toggle.on_change(handler);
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
        let on = self.on;
        let track_height = px(metrics.control_height_sm);
        let track_width = px(metrics.control_height_sm * 2.0);
        let thumb_size = px(metrics.control_height_sm - metrics.border_width * 2.0);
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
        self.toggle.render(
            "switch-track",
            track_style,
            move |track, theme, disabled| {
                let metrics = &theme.metrics;
                let thumb_offset = px(metrics.border_width);
                track.child(
                    div()
                        .size(thumb_size)
                        .mt(px(metrics.spacing_0))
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
                )
            },
            cx,
        )
    }
}

/// Convenience constructor for a controlled [`Switch`].
pub fn switch(id: impl Into<ElementId>, on: bool) -> Switch {
    Switch::new(id, on)
}
