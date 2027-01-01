//! Visual block `RowTint`: the hover and active fill of a row.
//!
//! Responsibility: paint `row_hover` on hover and `row_active` while the row
//! is the active one, so no row repeats the recipe by hand.

use gpui::{StatefulInteractiveElement, Styled};

use crate::theme::Theme;

/// Applies the row fill states to a row element.
pub struct RowTint;

impl RowTint {
    /// `row_active` while `active`, `row_hover` on hover; clear otherwise.
    pub fn apply<E: StatefulInteractiveElement + Styled>(el: E, theme: &Theme, active: bool) -> E {
        let (hover, on) = (theme.row_hover, theme.row_active);
        let el = if active { el.bg(on) } else { el };
        el.hover(move |s| s.bg(if active { on } else { hover }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{InteractiveElement as _, div};

    use super::*;

    #[test]
    fn active_row_is_filled_at_rest() {
        let t = Theme::light();
        let mut el = RowTint::apply(div().id("r"), &t, true);
        assert!(el.style().background.is_some());
        let mut rest = RowTint::apply(div().id("r"), &t, false);
        assert!(rest.style().background.is_none());
    }
}
