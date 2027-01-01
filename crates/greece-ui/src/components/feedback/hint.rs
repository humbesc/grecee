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
use gpui::{App, ElementId, Role, Window, div, px};

use crate::components::Tooltip;
use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// The glyph in the mark. Decorative: the mark is named by the tip.
const MARK_GLYPH: &str = "i";

/// An info mark with an instant tooltip.
#[derive(IntoElement)]
pub struct Hint {
    id: ElementId,
    tip: Msg,
}

impl Hint {
    /// Creates a hint with a stable id and the tip text.
    pub fn new(id: impl Into<ElementId>, tip: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            tip: tip.into(),
        }
    }
}

impl RenderOnce for Hint {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let mark = interactive(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(metrics.icon_size_md))
                .rounded(px(metrics.radius_full))
                .border(px(metrics.border_width))
                .border_color(theme.border)
                .text_color(theme.text_secondary)
                .text_size(px(metrics.font_size_xs))
                .cursor_default(),
            Interaction {
                id: self.id.clone(),
                role: Role::Note,
                label: self.tip.resolve(),
                disabled: false,
                focus: None,
                focusable: true,
            },
        )
        .hover(|style| style.border_color(theme.border_focused))
        .focus_visible(|style| style.border_color(theme.border_focused))
        .child(MARK_GLYPH);
        Tooltip::with_id((self.id, "tip"), self.tip)
            .delay(Duration::ZERO)
            .child(mark)
    }
}
