//! Visual block `RowTint`: the hover and active fill of a row.
//!
//! Responsibility: paint `row_hover` on hover and `row_active` while the row
//! is the active one, so no row repeats the recipe by hand.

use gpui::{StyleRefinement, Styled};

use crate::components::StateStyle;
use crate::theme::Theme;

/// Applies the row fill states to a row's state style.
pub struct RowTint;

impl RowTint {
    /// `row_active` while `active`, `row_hover` on hover; clear otherwise.
    /// Folded into the control's `StateStyle` so the element gets one hover
    /// style only (gpui panics on a second `.hover()`).
    pub fn apply(states: &mut StateStyle, theme: &Theme, active: bool) {
        let fill = if active { theme.row_active } else { theme.row_hover };
        let rest = active.then(|| StyleRefinement::default().bg(theme.row_active));
        states.layer(rest.as_ref(), &StyleRefinement::default().bg(fill));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_row_is_filled_at_rest() {
        let t = Theme::light();
        let mut active = StateStyle::new();
        RowTint::apply(&mut active, &t, true);
        assert!(active.for_state(crate::components::ControlState::Default).background.is_some());
        let mut rest = StateStyle::new();
        RowTint::apply(&mut rest, &t, false);
        assert!(rest.for_state(crate::components::ControlState::Default).background.is_none());
        assert!(rest.for_state(crate::components::ControlState::Hover).background.is_some());
    }
}
