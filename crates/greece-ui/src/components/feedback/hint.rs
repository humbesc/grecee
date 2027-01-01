//! A small info mark that shows a tooltip.
//!
//! Responsibility: put an "i" mark next to a control and show its tooltip the
//! moment the pointer reaches it (no delay). Layer: the tooltip's `popover`.
//! Role: a note named by the tip, so it is read when focused.
//!
//! Keyboard: Tab focuses the mark and a screen reader reads the tip.
//!
//! ```ignore
//! Hint::new("why-hint", "why-hint-text")
//! ```

use std::time::Duration;

use gpui::prelude::*;
use gpui::{App, ElementId, Role, Window, div, px, transparent_black};

use crate::blocks::{Border, ControlData, Layer, Radius, Shape};
use crate::components::Tooltip;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// The glyph in the mark. Decorative: the mark is named by the tip.
const MARK_GLYPH: &str = "i";

/// An info mark with an instant tooltip.
#[derive(IntoElement, crate::Block)]
#[block(level = Control)]
pub struct Hint {
    base: ControlData,
    tip: Msg,
}

impl Hint {
    /// Creates a hint with a stable id and the tip text.
    pub fn new(id: impl Into<ElementId>, tip: impl Into<Msg>) -> Self {
        let tip = tip.into();
        let mut base = ControlData::new(id, Role::Note);
        base.name = Some(tip.clone());
        // shortcut: the mark keeps its 1px outline, which `FocusRing` (a clear
        // 2px border) would replace, so the ring is off and focus-visible is
        // set by hand with the same `focus_ring` token. Upgrade when FocusRing
        // can draw over a visible border.
        base.ring = false;
        base.frame.layer = Layer::Page;
        base.frame.shape = Shape::new(Radius::Full, Border::Hairline);
        Self { base, tip }
    }
}

impl RenderOnce for Hint {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let metrics = &theme.metrics;
        let id = self.base.id.clone();
        let (hover, ring) = (theme.border_hover, theme.focus_ring);
        let root = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(metrics.icon_size_md))
            .cursor_default();
        // Later calls win over the layer: no fill, secondary ink, plain border.
        let mark = self
            .base
            .wire(root, window, cx)
            .bg(transparent_black())
            .border_color(theme.border)
            .text_color(theme.text_secondary)
            .text_size(px(metrics.font_size_xs))
            .hover(move |style| style.border_color(hover))
            .focus_visible(move |style| style.border_color(ring))
            .child(MARK_GLYPH);
        Tooltip::with_id((id, "tip"), self.tip)
            .delay(Duration::ZERO)
            .child(mark)
    }
}
