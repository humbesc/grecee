//! A short label that appears when the pointer rests on a trigger.
//!
//! Responsibility: attach a themed label to a trigger and name it for
//! assistive technology. The label sits on the Overlay level: hovering the
//! trigger asks the disclosure to open after a delay
//! (`metrics.motion.tooltip_delay_ms`, or [`Tooltip::delay`]), and leaving
//! cancels a pending open and closes it, so it does not flicker while the
//! pointer crosses the trigger.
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
use gpui::{AnyElement, App, ElementId, IntoElement, Role, Window, div, px};

use crate::blocks::behavior::Dismiss;
use crate::blocks::levels::{FocusClaim, Host, Overlay as OverlayLevel, OverlayData};
use crate::blocks::visual::Layer;
use crate::blocks::behavior::Placement;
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

/// A themed tooltip attached to a trigger child.
///
/// The default state opens on hover. Set [`Tooltip::open`] to keep the bubble
/// shown, which is useful for deterministic previews and tests.
#[derive(IntoElement)]
pub struct Tooltip {
    content: Msg,
    trigger: Option<AnyElement>,
    delay: Option<Duration>,
    aria_label: Option<Msg>,
    overlay: OverlayData,
}

impl OverlayLevel for Tooltip {
    fn overlay_mut(&mut self) -> &mut OverlayData {
        &mut self.overlay
    }
}

/// The overlay of a tooltip: no focus move, no dismiss by outside click, the bubble paints itself.
fn overlay_data(id: ElementId) -> OverlayData {
    let mut overlay = OverlayData::new(id);
    overlay.host = Host::Anchored { placement: Placement::BottomStart, at: None };
    overlay.focus = FocusClaim::Keep;
    overlay.dismiss = Dismiss { escape: true, outside: false, scrim: false, exclude: None };
    overlay.surface = Layer::Clear;
    overlay.role = Role::Tooltip;
    overlay.disclosure.return_focus = false;
    overlay
}

impl Tooltip {
    /// Creates a tooltip with the given content.
    pub fn new(content: impl Into<Msg>) -> Self {
        Self {
            content: content.into(),
            trigger: None,
            delay: None,
            aria_label: None,
            overlay: overlay_data("greece-tooltip".into()),
        }
    }

    /// Creates a tooltip with an explicit stable id.
    pub fn with_id(id: impl Into<ElementId>, content: impl Into<Msg>) -> Self {
        Self::new(content).id(id)
    }

    /// Sets a stable element id.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.overlay.id = id.into();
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

    /// `true` keeps the bubble shown (controlled). `false` is the default: hover decides.
    pub fn open(mut self, open: bool) -> Self {
        self.overlay.disclosure.open = open.then_some(true);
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { content, trigger, delay, aria_label, mut overlay } = self;
        let theme = cx.theme();
        overlay.disclosure.open_delay = delay
            .unwrap_or_else(|| Duration::from_millis(theme.metrics.motion.tooltip_delay_ms.into()));
        let label = aria_label.as_ref().unwrap_or(&content).resolve();
        let id = overlay.id.clone();
        overlay.label.get_or_insert_with(|| content.clone());
        let handle = overlay.state(window, cx);

        // Only the trigger is hovered: the bubble is outside this element.
        let trigger = div()
            .id((id.clone(), "trigger"))
            .on_hover(move |hovered, _, cx| {
                if *hovered {
                    handle.open(cx);
                } else {
                    handle.close(cx);
                }
            })
            .children(trigger)
            .into_any_element();
        let hosted = overlay.host(Some(trigger), bubble(&content, cx).into_any_element(), window, cx);
        div()
            .id((id.clone(), "tooltip"))
            .accessibility_id(id.to_string())
            .role(Role::Tooltip)
            .aria_label(label)
            .child(hosted)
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
