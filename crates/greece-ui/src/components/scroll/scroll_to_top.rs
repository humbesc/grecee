//! A button that returns a scrolled region to its top.
//!
//! Responsibility: show a "back to top" [`Button`] once a region has scrolled
//! past a threshold, and send the region to its top when pressed. It draws
//! nothing before that. Place it over the region yourself (for example in a
//! corner with `absolute()`), so the caller owns the layout and layer.
//!
//! Keyboard: it is a button, so Enter and Space press it.
//!
//! ```ignore
//! ScrollToTop::new("log-top", &handle).after_rows(8.0)
//! ```

use gpui::prelude::*;
use gpui::{App, ElementId, Empty, Pixels, ScrollHandle, Window, px};

use super::smooth_scroll::SmoothScroll;
use crate::components::{Button, ButtonVariant};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// Rows scrolled before the button appears, when the caller does not say.
const DEFAULT_ROWS: f32 = 5.0;

/// A button that appears after scrolling and returns to the top.
#[derive(IntoElement)]
pub struct ScrollToTop {
    id: ElementId,
    handle: ScrollHandle,
    rows: f32,
    label: Msg,
    smooth: Option<SmoothScroll>,
}

impl ScrollToTop {
    /// Creates the button for the region behind `handle`.
    pub fn new(id: impl Into<ElementId>, handle: &ScrollHandle) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            rows: DEFAULT_ROWS,
            label: Msg::key("greece-scroll-to-top-label"),
            smooth: None,
        }
    }

    /// Shows the button after the region scrolled more than `rows` rows.
    /// A row is one control height.
    pub fn after_rows(mut self, rows: f32) -> Self {
        self.rows = rows.max(0.0);
        self
    }

    /// Overrides the label message.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = label.into();
        self
    }

    /// Glides to the top through `smooth` instead of jumping.
    pub fn smooth(mut self, smooth: &SmoothScroll) -> Self {
        self.smooth = Some(smooth.clone());
        self
    }

    /// True once `scrolled` passes `rows` rows of height `row`.
    fn shown(scrolled: Pixels, rows: f32, row: f32) -> bool {
        scrolled.as_f32() > rows * row
    }
}

impl RenderOnce for ScrollToTop {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let row = cx.theme().metrics.control_height_md;
        let scrolled = -self.handle.offset().y;
        if !Self::shown(scrolled, self.rows, row) {
            return Empty.into_any_element();
        }
        let (handle, smooth) = (self.handle, self.smooth);
        Button::new(self.id, self.label.resolve())
            .variant(ButtonVariant::Secondary)
            .on_click(move |_, window, _| {
                match &smooth {
                    Some(smooth) => smooth.scroll_to(px(0.0), px(0.0)),
                    None => {
                        let x = handle.offset().x;
                        handle.set_offset(gpui::point(x, px(0.0)));
                    }
                }
                window.refresh();
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appears_only_past_the_threshold() {
        assert!(!ScrollToTop::shown(px(100.0), 5.0, 20.0));
        assert!(ScrollToTop::shown(px(101.0), 5.0, 20.0));
    }
}
