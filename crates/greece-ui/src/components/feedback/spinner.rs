//! Theme-aware loading spinner primitive.

use gpui::prelude::*;
use gpui::{App, ElementId, Pixels, Role, SharedString, Window, div, px};

use crate::theme::ThemeContextExt as _;

/// An indeterminate loading indicator.
#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    size: Option<Pixels>,
    label: Option<SharedString>,
    show_label: bool,
}

impl Spinner {
    /// Creates a spinner with the default accessible "Loading…" label.
    pub fn new() -> Self {
        Self {
            id: "greece-spinner".into(),
            size: None,
            label: None,
            show_label: false,
        }
    }

    /// Creates a spinner with an explicit stable id.
    pub fn with_id(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            ..Self::new()
        }
    }

    /// Sets a stable element id.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Overrides the indicator size.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the accessible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets whether the accessible label is also rendered as text.
    pub fn show_label(mut self, show: bool) -> Self {
        self.show_label = show;
        self
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Spinner {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let size = self.size.unwrap_or_else(|| px(metrics.control_height_sm));
        let label = self
            .label
            .unwrap_or_else(|| crate::t!("greece-loading").into());
        let accessibility_id = self.id.to_string();

        div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_2))
            .role(Role::ProgressIndicator)
            .aria_label(label.clone())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(size)
                    .rounded(px(metrics.radius_full))
                    .border(px(metrics.border_width))
                    .border_color(theme.border)
                    .child(
                        div()
                            .size(px(metrics.spacing_2))
                            .rounded(px(metrics.radius_full))
                            .bg(theme.accent),
                    ),
            )
            .when(self.show_label, |this| {
                this.child(
                    div()
                        .text_color(theme.text_secondary)
                        .text_size(px(metrics.font_size_md))
                        .child(label),
                )
            })
    }
}

/// Convenience constructor for a [`Spinner`].
pub fn spinner() -> Spinner {
    Spinner::new()
}
