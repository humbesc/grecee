//! Tooltip primitive.
//!
//! The trigger uses GPUI's native tooltip lifecycle. The tooltip surface is a
//! small renderable view so it can read the same theme and metrics globals as
//! the rest of the component tree.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, ElementId, IntoElement, Render, Role, SharedString, Window, div, px,
};

use crate::theme::ThemeContextExt as _;

struct TooltipSurface {
    content: SharedString,
}

impl Render for TooltipSurface {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        div()
            .max_w(px(metrics.control_height_md * 8.0))
            .px(px(metrics.spacing_2))
            .py(px(metrics.spacing_1))
            .rounded(px(metrics.radius_sm))
            .border(px(metrics.border_width))
            .border_color(theme.border)
            .bg(theme.surface)
            .text_color(theme.text_primary)
            .text_size(px(metrics.font_size_sm))
            .child(self.content.clone())
    }
}

/// A themed tooltip attached to a trigger child.
///
/// The default state uses GPUI's hover lifecycle. Set [`Tooltip::open`] to
/// render the bubble inline, which is useful for deterministic previews and
/// tests.
#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    content: SharedString,
    trigger: Option<AnyElement>,
    open: bool,
    delay: Option<Duration>,
    aria_label: Option<SharedString>,
}

impl Tooltip {
    /// Creates a tooltip with the given content.
    pub fn new(content: impl Into<SharedString>) -> Self {
        Self {
            id: "greece-tooltip".into(),
            content: content.into(),
            trigger: None,
            open: false,
            delay: None,
            aria_label: None,
        }
    }

    /// Creates a tooltip with an explicit stable id.
    pub fn with_id(id: impl Into<ElementId>, content: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            ..Self::new(content)
        }
    }

    /// Sets a stable element id.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Sets the element that triggers the tooltip on hover.
    pub fn child(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(trigger.into_any_element());
        self
    }

    /// Alias for [`Tooltip::child`].
    pub fn trigger(self, trigger: impl IntoElement) -> Self {
        self.child(trigger)
    }

    /// Sets whether the tooltip bubble is rendered inline.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Sets the hover delay before the tooltip appears.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = Some(delay);
        self
    }

    /// Overrides the accessible name. Defaults to the tooltip content.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
}

impl RenderOnce for Tooltip {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let aria_label = self.aria_label.unwrap_or_else(|| self.content.clone());
        let accessibility_id = self.id.to_string();
        let content = self.content.clone();
        let bubble = || {
            div()
                .px(px(metrics.spacing_2))
                .py(px(metrics.spacing_1))
                .rounded(px(metrics.radius_sm))
                .border(px(metrics.border_width))
                .border_color(theme.border)
                .bg(theme.surface)
                .text_color(theme.text_primary)
                .text_size(px(metrics.font_size_sm))
                .child(content.clone())
        };

        let mut element = div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .role(Role::Tooltip)
            .aria_label(aria_label)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(metrics.spacing_1))
                    .when_some(self.trigger, |this, trigger| this.child(trigger))
                    .when(self.open, |this| this.child(bubble())),
            );

        if !self.open {
            let content = self.content;
            element = element.tooltip(move |_, cx| {
                let content = content.clone();
                let view = cx.new(|_| TooltipSurface { content });
                view.into()
            });
            if let Some(delay) = self.delay {
                element = element.tooltip_show_delay(delay);
            }
        }

        element
    }
}

/// Convenience constructor for a [`Tooltip`].
pub fn tooltip(content: impl Into<SharedString>) -> Tooltip {
    Tooltip::new(content)
}
