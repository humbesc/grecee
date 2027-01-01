//! Visual block `FocusRing`: the one focus-visible rule (D2).
//!
//! Responsibility: reserve a border of `metrics.focus_ring_width`, transparent
//! at rest, and color it `theme.focus_ring` on focus-visible, so focus never
//! shifts layout.

use gpui::{Hsla, StatefulInteractiveElement, Styled, px, transparent_black};

use crate::theme::Theme;

/// Applies the focus ring to a focusable element.
pub struct FocusRing;

impl FocusRing {
    /// Reserves the ring border, clear at rest, `focus_ring` while focus-visible.
    pub fn apply<E: StatefulInteractiveElement + Styled>(mut el: E, theme: &Theme) -> E {
        let ring: Hsla = theme.focus_ring;
        el = el
            .border(px(theme.metrics.focus_ring_width))
            .border_color(transparent_black());
        el.focus_visible(move |s| s.border_color(ring))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{InteractiveElement as _, div};

    use super::*;

    #[test]
    fn reserves_clear_border_of_ring_width() {
        let t = Theme::light();
        let mut el = FocusRing::apply(div().id("f"), &t);
        let s = el.style();
        assert_eq!(s.border_widths.left, Some(px(t.metrics.focus_ring_width).into()));
        assert_eq!(s.border_color, Some(transparent_black()));
    }
}
