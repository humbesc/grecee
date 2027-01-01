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

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ElementId, FocusHandle, KeyDownEvent, Role, StyleRefinement, Window, div, px};
use unic_langid::CharacterDirection;

use super::child_id;
use crate::blocks::behavior::TabStop;
use crate::blocks::prelude::*;
use crate::components::style::StateStyle;
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// Dots drawn when the caller does not set a maximum.
const DEFAULT_MAX_VISIBLE: usize = 7;

/// The text direction of the first requested locale.
fn locale_dir() -> TextDir {
    match crate::i18n::locale_chain().first() {
        Some(l) if l.character_direction() == CharacterDirection::RTL => TextDir::Rtl,
        _ => TextDir::Ltr,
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
        let slots = self.max_visible.max(1).min(self.count);
        let roving = Roving {
            id: child_id(&self.id, "roving"),
            len: slots,
            axis: Axis::Both,
            mode: RovingMode::Handles,
            edge: Edge::Clamp,
            follow: false,
            typeahead: false,
        };
        let state = roving.state(window, cx);
        let handles: Rc<Vec<FocusHandle>> = Rc::new(
            (0..slots)
                .filter_map(|s| state.read(cx).handle(s).cloned())
                .collect(),
        );
        let theme = &cx.theme().clone();
        let metrics = &theme.metrics;
        let shown = crate::blocks::window(
            self.count,
            self.current,
            self.max_visible,
            WindowMode::Centered,
        );
        let current_slot =
            self.current.clamp(shown.start, shown.end.saturating_sub(1)) - shown.start;
        // Roving tab stop: only the current dot is reachable with Tab. The
        // element registers the handle's own flag, so track the updated copies.
        let slot_enabled = vec![true; slots];
        let handles: Rc<Vec<FocusHandle>> = Rc::new(
            handles
                .iter()
                .enumerate()
                .map(|(slot, h)| {
                    let own =
                        roving.tab_stop(slot, Some(current_slot), &slot_enabled) == TabStop::Own;
                    h.clone().tab_stop(own)
                })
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
            let (count, max, start, handles, roving) = (
                self.count,
                self.max_visible,
                shown.start,
                handles.clone(),
                roving.clone(),
            );
            row = row.on_key_down(move |event: &KeyDownEvent, window, cx| {
                let Some(slot) = handles.iter().position(|h| h.is_focused(window)) else {
                    return;
                };
                // Page Up and Page Down are not dot keys.
                if matches!(event.keystroke.key.as_str(), "pageup" | "pagedown") {
                    return;
                }
                let enabled = vec![true; count];
                let Some(target) = roving.on_key(event, Some(start + slot), &enabled, locale_dir())
                else {
                    return;
                };
                // The caller will slide the window to `target`; focus the slot it lands in.
                let landing =
                    target - crate::blocks::window(count, target, max, WindowMode::Centered).start;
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
