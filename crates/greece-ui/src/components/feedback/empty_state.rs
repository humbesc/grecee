//! A centered label with a reason line.
//!
//! Responsibility: tell the reader a list or page has nothing to show and,
//! optionally, why. Layer: none. Role: a group named by the label. Not
//! interactive.
//!
//! ```ignore
//! EmptyState::new("no-songs").reason("no-songs-reason")
//! ```

use gpui::prelude::*;
use gpui::{App, ElementId, Role, Window, div, px};

use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// "Nothing here" with an optional reason.
#[derive(IntoElement)]
pub struct EmptyState {
    id: ElementId,
    label: Msg,
    reason: Option<Msg>,
}

impl EmptyState {
    /// Creates an empty state with the default "Nothing here" label.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: Msg::key("greece-empty-state"),
            reason: None,
        }
    }

    /// Replaces the label.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = label.into();
        self
    }

    /// Adds a second, quieter line that says why.
    pub fn reason(mut self, reason: impl Into<Msg>) -> Self {
        self.reason = Some(reason.into());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let label = self.label.resolve();
        div()
            .id(self.id.clone())
            .accessibility_id(self.id.to_string())
            .role(Role::Group)
            .aria_label(label.clone())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(metrics.spacing_1))
            .size_full()
            .p(px(metrics.spacing_4))
            .text_center()
            .child(
                div()
                    .text_color(theme.text_primary)
                    .text_size(px(metrics.font_size_lg))
                    .child(label),
            )
            .children(self.reason.map(|reason| {
                div()
                    .text_color(theme.text_secondary)
                    .text_size(px(metrics.font_size_md))
                    .child(reason.resolve())
            }))
    }
}
