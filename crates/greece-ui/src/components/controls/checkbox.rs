//! Controlled checkbox: checked, unchecked or indeterminate.
//!
//! Responsibility: draw the box and check mark; the row, labels,
//! states and wiring come from the shared `Toggle`.
//!
//! Layer: sits on whatever surface holds it (it draws its own `surface` fill).
//! States: default, hover, pressed, focus-visible, disabled, checked, indeterminate.
//!
//! Keyboard: Tab focuses, Space (or Enter) toggles. An indeterminate box
//! becomes checked.
//!
//! ```ignore
//! Checkbox::new("agree", checked)
//!     .label("greece-demo-agree")
//!     .on_change(|next, _window, cx| { /* store `next` */ });
//! Checkbox::new("all", false).indeterminate(true);
//! ```

use gpui::prelude::*;
use gpui::{App, ElementId, Role, StyleRefinement, Window, div, px};

use super::switch::state_amount;
use super::toggle::Toggle;
use crate::Block;
use crate::components::style::StateStyle;
use crate::msg::Msg;

/// Glyph of the checked mark. A glyph, not a size or color, so it is a const.
const CHECK_MARK: &str = "✓";
/// Glyph of the indeterminate mark.
const MIXED_MARK: &str = "–";

/// A controlled checkbox.
///
/// Clicking reports `!checked` through `on_change`; the application owns the
/// state and decides whether to update it.
#[derive(IntoElement, Block)]
#[block(level = Chosen, via = toggle)]
pub struct Checkbox {
    checked: bool,
    indeterminate: bool,
    toggle: Toggle,
}

impl Checkbox {
    /// Creates a checkbox with a stable id and controlled checked state.
    pub fn new(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            checked,
            indeterminate: false,
            toggle: Toggle::new(id, Role::CheckBox, checked),
        }
    }

    /// Sets a visible and accessible label. A `&'static str` is an i18n key.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.toggle = self.toggle.label(label);
        self
    }

    /// Shows the partly-checked state (a dash). Wins over `checked` for the
    /// mark; the next click reports `true`.
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self.toggle = self.toggle.mixed(indeterminate);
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use crate::theme::ThemeContextExt as _;
        let (checked, mixed) = (self.checked, self.indeterminate);
        let filled = checked || mixed;
        let amount = state_amount(self.toggle.id(), filled, window, cx).clamp(0.0, 1.0);
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let layer = |on: bool| {
            StyleRefinement::default()
                .border_color(if on { theme.accent } else { theme.border })
                .bg(if on { theme.accent } else { theme.surface })
        };
        let box_style = StateStyle::new()
            .default(
                StateStyle::blend(&layer(false), &layer(true), amount)
                    .size(px(metrics.font_size_lg))
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(px(metrics.radius_sm))
                    .border(px(metrics.border_width))
                    .text_size(px(metrics.font_size_sm))
                    .text_color(theme.accent_foreground),
            )
            .hover(StyleRefinement::default().border_color(theme.border_hover))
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
            move |mark, _theme, _disabled| {
                // The glyph fades with the State channel and stays until it has faded out.
                if amount <= 0.0 {
                    return mark;
                }
                let glyph = if mixed { MIXED_MARK } else { CHECK_MARK };
                mark.child(div().opacity(amount).child(glyph))
            },
            window,
            cx,
        )
    }
}

/// Convenience constructor for a controlled [`Checkbox`].
pub fn checkbox(id: impl Into<ElementId>, checked: bool) -> Checkbox {
    Checkbox::new(id, checked)
}
