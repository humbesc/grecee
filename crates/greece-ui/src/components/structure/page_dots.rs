//! A row of dots for a paged view.
//!
//! Single responsibility: show which page of a paged view is current and
//! report a request for another page. The page stays with the caller
//! (controlled).
//!
//! Layer: sits on whatever surface holds it. The current dot is a wide accent
//! pill. When there are more pages than [`PageDots::max_visible`], only a
//! window of dots around the current page is drawn, and the dots at the cut
//! edges are smaller. States: default, hover, current, focus-visible.
//!
//! Keyboard: Tab moves between dots, Enter or Space picks the focused dot.
//!
//! ```ignore
//! PageDots::new("pages", 12, page)
//!     .on_select(|next, _window, _cx| { /* store `next` */ })
//! ```

use std::ops::Range;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ElementId, Role, Window, div, px};

use super::child_id;
use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// Dots drawn when the caller does not set a maximum.
const DEFAULT_MAX_VISIBLE: usize = 7;

/// The pages drawn when there are `count` pages, `current` is chosen and at most `max` fit.
/// The window is centered on `current` and stays inside `0..count`.
fn window(count: usize, current: usize, max: usize) -> Range<usize> {
    let max = max.max(1);
    if count <= max {
        return 0..count;
    }
    let start = current.saturating_sub(max / 2).min(count - max);
    start..start + max
}

/// A row of page dots.
#[derive(IntoElement)]
pub struct PageDots {
    id: ElementId,
    count: usize,
    current: usize,
    max_visible: usize,
    on_select: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
}

impl PageDots {
    /// Creates dots for `count` pages with page `current` (zero-based) chosen.
    pub fn new(id: impl Into<ElementId>, count: usize, current: usize) -> Self {
        Self {
            id: id.into(),
            count,
            current,
            max_visible: DEFAULT_MAX_VISIBLE,
            on_select: None,
        }
    }

    /// Sets how many dots are drawn at most.
    pub fn max_visible(mut self, max: usize) -> Self {
        self.max_visible = max;
        self
    }

    /// Reports the page the user picks.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for PageDots {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let shown = window(self.count, self.current, self.max_visible);
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_1))
            .id(child_id(&self.id, "dots"))
            .role(Role::Group)
            .aria_label(Msg::key("greece-page-dots-label").resolve());
        for page in shown.clone() {
            let current = page == self.current;
            let at_cut = (page == shown.start && shown.start > 0)
                || (page + 1 == shown.end && shown.end < self.count);
            let height = if at_cut {
                metrics.spacing_1
            } else {
                metrics.spacing_2
            };
            let width = if current { metrics.spacing_4 } else { height };
            let label = Msg::key("greece-page-dots-page")
                .arg("page", (page + 1) as i64)
                .arg("count", self.count as i64)
                .resolve();
            let mut dot = interactive(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(metrics.spacing_1))
                    .rounded(px(metrics.radius_full))
                    .border(px(metrics.border_width))
                    .border_color(gpui::transparent_black())
                    .cursor_pointer(),
                Interaction {
                    id: child_id(&self.id, format!("page-{page}")),
                    role: Role::Button,
                    label,
                    disabled: false,
                    focus: None,
                    focusable: true,
                },
            )
            .aria_selected(current)
            .aria_position_in_set(page + 1)
            .aria_size_of_set(self.count)
            .focus_visible(|s| s.border_color(theme.border_focused))
            .child(
                div()
                    .w(px(width))
                    .h(px(height))
                    .rounded(px(metrics.radius_full))
                    .bg(if current {
                        theme.accent
                    } else {
                        theme.text_disabled
                    }),
            );
            if let Some(on_select) = self.on_select.clone() {
                dot = dot.on_click(move |_, window, cx| on_select(page, window, cx));
            }
            row = row.child(dot);
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_centers_on_current_and_stays_inside() {
        assert_eq!(window(3, 1, 7), 0..3);
        assert_eq!(window(20, 0, 7), 0..7);
        assert_eq!(window(20, 10, 7), 7..14);
        assert_eq!(window(20, 19, 7), 13..20);
        assert_eq!(window(20, 5, 0), 5..6);
    }
}
