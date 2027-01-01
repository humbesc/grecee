//! A short label that appears when the pointer rests on a trigger.
//!
//! Responsibility: attach a themed label to a trigger and name it for
//! assistive technology. The hover lifecycle is GPUI's native one: the label
//! shows after a delay (`metrics.motion.tooltip_delay_ms`, or
//! [`Tooltip::delay`]) once the pointer rests, and hides when it leaves, so it
//! does not flicker while the pointer crosses the trigger.
//!
//! Layer: `popover`. Text is a [`Msg`], resolved when the label is drawn.
//!
//! Keyboard: a tooltip is not focusable. The trigger keeps its own keys; the
//! text is exposed as the tooltip node for assistive technology.
//!
//! ```ignore
//! Tooltip::new("tooltip-save").child(IconButton::new("save", "icons/save.svg", "Save"))
//! // or, on any element:
//! Button::new("b", "Go").tipped("tip-id", "tooltip-go")
//! ```

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, ElementId, IntoElement, Render, Role, Window, div, px,
};

use crate::msg::Msg;
use crate::surface::Glass as _;
use crate::theme::ThemeContextExt as _;

/// Widest a tooltip grows, in multiples of the medium control height.
const MAX_WIDTH_CONTROLS: f32 = 8.0;

/// Draws the label on the popover layer.
fn bubble(content: &Msg, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    let metrics = &theme.metrics;
    div()
        .max_w(px(metrics.control_height_md * MAX_WIDTH_CONTROLS))
        .px(px(metrics.spacing_2))
        .py(px(metrics.spacing_1))
        .rounded(px(metrics.radius_sm))
        .popover_surface(cx)
        .text_size(px(metrics.font_size_sm))
        .child(content.resolve())
}

struct TooltipSurface {
    content: Msg,
}

impl Render for TooltipSurface {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        bubble(&self.content, cx)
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
    content: Msg,
    trigger: Option<AnyElement>,
    open: bool,
    delay: Option<Duration>,
    aria_label: Option<Msg>,
}

impl Tooltip {
    /// Creates a tooltip with the given content.
    pub fn new(content: impl Into<Msg>) -> Self {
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
    pub fn with_id(id: impl Into<ElementId>, content: impl Into<Msg>) -> Self {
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

    /// Sets the hover delay before the tooltip appears. The default is
    /// `metrics.motion.tooltip_delay_ms`.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = Some(delay);
        self
    }

    /// Overrides the accessible name. Defaults to the tooltip content.
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
}

impl RenderOnce for Tooltip {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let spacing = px(theme.metrics.spacing_1);
        let delay = self
            .delay
            .unwrap_or_else(|| Duration::from_millis(theme.metrics.motion.tooltip_delay_ms.into()));
        let label = self.aria_label.as_ref().unwrap_or(&self.content).resolve();
        let accessibility_id = self.id.to_string();
        let inline = self.open.then(|| bubble(&self.content, cx));

        let mut element = div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .role(Role::Tooltip)
            .aria_label(label)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(spacing)
                    .children(self.trigger)
                    .children(inline),
            );

        if !self.open {
            let content = self.content;
            element = element
                .tooltip(move |_, cx| {
                    let content = content.clone();
                    cx.new(|_| TooltipSurface { content }).into()
                })
                .tooltip_show_delay(delay);
        }
        element
    }
}

/// Convenience constructor for a [`Tooltip`].
pub fn tooltip(content: impl Into<Msg>) -> Tooltip {
    Tooltip::new(content)
}

/// Gives any element a tooltip: `element.tipped("id", "message-key")`.
pub trait Tipped: IntoElement + Sized {
    /// Wraps `self` as the trigger of a tooltip with a stable id.
    fn tipped(self, id: impl Into<ElementId>, tip: impl Into<Msg>) -> Tooltip {
        Tooltip::with_id(id, tip).child(self)
    }
}

impl<T: IntoElement> Tipped for T {}
