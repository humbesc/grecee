//! A row of dots for a paged view.
//!
//! Responsibility: show which page of a paged view is current and
//! report a request for another page. The page stays with the caller
//! (controlled).
//!
//! Layer: sits on whatever surface holds it. The current dot is a wide accent
//! pill. When there are more pages than [`PageDots::max_visible`], only a
//! window of dots around the current page is drawn, and the dots at the cut
//! edges are smaller. States: default, hover, current, focus-visible.
//!
//! Keyboard: the group is one tab stop (the current dot). Left, Up, Right and
//! Down move to the neighbor page and pick it, Home and End pick the first and
//! last page, Enter or Space picks the focused dot.
//!
//! ```ignore
//! PageDots::new("pages", 12, page)
//!     .on_select(|next, _window, _cx| { /* store `next` */ })
//! ```

use std::ops::Range;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ElementId, FocusHandle, KeyDownEvent, Role, StyleRefinement, Window, div, px};

use super::child_id;
use crate::blocks::prelude::*;
use crate::components::style::StateStyle;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// Dots drawn when the caller does not set a maximum.
const DEFAULT_MAX_VISIBLE: usize = 7;

/// The pages drawn when there are `count` pages, `current` is chosen and at most `max` fit.
/// The window is centered on `current` and stays inside `0..count`.
fn window_range(count: usize, current: usize, max: usize) -> Range<usize> {
    let max = max.max(1);
    if count <= max {
        return 0..count;
    }
    let start = current.saturating_sub(max / 2).min(count - max);
    start..start + max
}

/// The page a key asks for, or `None` when the key is not one of ours.
fn key_target(key: &str, focused: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match key {
        "left" | "up" => Some(focused.saturating_sub(1)),
        "right" | "down" => Some((focused + 1).min(last)),
        "home" => Some(0),
        "end" => Some(last),
        _ => None,
    }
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // One focus handle per drawn slot, so focus stays put while the window slides.
        let handles: Rc<Vec<FocusHandle>> = Rc::new(
            (0..self.max_visible.max(1).min(self.count))
                .map(|slot| {
                    window
                        .use_keyed_state((self.id.clone(), format!("focus-{slot}")), cx, |_, cx| {
                            cx.focus_handle()
                        })
                        .read(cx)
                        .clone()
                })
                .collect(),
        );
        let theme = &cx.theme().clone();
        let metrics = &theme.metrics;
        let shown = window_range(self.count, self.current, self.max_visible);
        let current_slot =
            self.current.clamp(shown.start, shown.end.saturating_sub(1)) - shown.start;
        // Roving tab stop: only the current dot is reachable with Tab. The
        // element registers the handle's own flag, so track the updated copies.
        let handles: Rc<Vec<FocusHandle>> = Rc::new(
            handles
                .iter()
                .enumerate()
                .map(|(slot, h)| h.clone().tab_stop(slot == current_slot))
                .collect(),
        );
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_1))
            .id(child_id(&self.id, "dots"))
            .role(Role::Group)
            .aria_label(Msg::key("greece-page-dots-label").resolve());
        if let Some(on_select) = self.on_select.clone() {
            let (count, max, start, handles) =
                (self.count, self.max_visible, shown.start, handles.clone());
            row = row.on_key_down(move |event: &KeyDownEvent, window, cx| {
                let Some(slot) = handles.iter().position(|h| h.is_focused(window)) else {
                    return;
                };
                let Some(target) = key_target(&event.keystroke.key, start + slot, count) else {
                    return;
                };
                // The caller will slide the window to `target`; focus the slot it lands in.
                let landing = target - window_range(count, target, max).start;
                if let Some(handle) = handles.get(landing) {
                    window.focus(handle, cx);
                }
                on_select(target, window, cx);
                cx.stop_propagation();
            });
        }
        for (slot, page) in shown.clone().enumerate() {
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
            let mut control =
                ControlData::new(child_id(&self.id, format!("page-{page}")), Role::Button);
            control.name = Some(Msg::literal(label));
            control.focus = Some(handles[slot].clone());
            control.frame.shape = Shape::new(Radius::Full, Border::None);
            // A dot has no surface of its own: clear the level's default fill.
            control.states = StateStyle::new().default(
                StyleRefinement::default()
                    .bg(gpui::transparent_black())
                    .border(px(metrics.border_width)),
            );
            let base = div()
                .flex()
                .items_center()
                .justify_center()
                .p(px(metrics.spacing_1))
                .cursor_pointer();
            let mut dot = control
                .wire(base, window, cx)
                .aria_selected(current)
                .aria_position_in_set(page + 1)
                .aria_size_of_set(self.count)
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
    fn keys_pick_neighbor_first_and_last() {
        assert_eq!(key_target("left", 0, 5), Some(0));
        assert_eq!(key_target("right", 4, 5), Some(4));
        assert_eq!(key_target("right", 1, 5), Some(2));
        assert_eq!(key_target("home", 3, 5), Some(0));
        assert_eq!(key_target("end", 3, 5), Some(4));
        assert_eq!(key_target("a", 3, 5), None);
        assert_eq!(key_target("end", 0, 0), None);
    }

    #[test]
    fn window_centers_on_current_and_stays_inside() {
        assert_eq!(window_range(3, 1, 7), 0..3);
        assert_eq!(window_range(20, 0, 7), 0..7);
        assert_eq!(window_range(20, 10, 7), 7..14);
        assert_eq!(window_range(20, 19, 7), 13..20);
        assert_eq!(window_range(20, 5, 0), 5..6);
    }
}
