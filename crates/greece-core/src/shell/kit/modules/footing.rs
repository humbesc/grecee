//! The footing module: the bottom action row and the panel toggles.

use crate::bar::{BarContent, BarItem};
use crate::room::AppWidth;
use crate::shell::Region;
use gpui::{
    AnyElement, App, AppContext as _, Div, Entity, FocusHandle, Hsla, InteractiveElement,
    IntoElement, ParentElement, Pixels, StatefulInteractiveElement, Styled, Subscription, Window,
    div, px,
};
use greece_ui::ThemeContextExt;

use crate::shell::kit::capability::{Measured, Rendered, ScreenAware, ScreenParts};
use crate::shell::kit::frame::Frame;

/// The bottom row: screen-provided bar items plus toggles for the side panels.
///
/// It is shown when the screen supplied bar content, or when a Left or Right
/// panel exists and toggles are on.
pub struct FootingBar {
    panel_toggles: bool,
    bar: BarContent,
    visible: bool,
    has_left: bool,
    has_right: bool,
    overflow_open: bool,
    focus: Option<FocusHandle>,
    focus_guard: Option<(Entity<()>, Subscription)>,
}

impl Default for FootingBar {
    fn default() -> Self {
        Self::bar()
    }
}

impl FootingBar {
    /// A footing row that shows the screen's bar content.
    pub fn bar() -> Self {
        Self {
            panel_toggles: true,
            bar: BarContent::new(),
            visible: false,
            has_left: false,
            has_right: false,
            overflow_open: false,
            focus: None,
            focus_guard: None,
        }
    }

    /// Shows toggles for the Left and Right panels. On by default.
    pub fn panel_toggles(mut self, panel_toggles: bool) -> Self {
        self.panel_toggles = panel_toggles;
        self
    }

    /// Refreshes visibility from the panels that exist.
    pub fn sync(&mut self, has_left: bool, has_right: bool) {
        let (left, right) = if self.panel_toggles {
            (has_left, has_right)
        } else {
            (false, false)
        };
        self.has_left = left;
        self.has_right = right;
        self.visible = self.bar.has_content() || left || right;
    }

    /// Height of the row, or zero when it is not shown.
    pub fn height(&self) -> Pixels {
        if self.visible {
            self.bar.inline_height()
        } else {
            px(0.0)
        }
    }

    /// True while the overflow content replaces the row.
    pub fn is_overflow_open(&self) -> bool {
        self.overflow_open
    }

    /// Closes the overflow content.
    pub fn close_overflow(&mut self) {
        self.overflow_open = false;
        self.focus_guard = None;
    }

    fn overflow_needed(
        &self,
        app_width: AppWidth,
        controls: Pixels,
        viewport_width: Pixels,
    ) -> bool {
        let bar = &self.bar;
        let mut required = bar.center_min_for(app_width)
            + controls
            + px(16.0)
            + if bar.overflow_content().is_some() {
                px(32.0)
            } else {
                px(0.0)
            };
        for item in bar.left_items().iter().chain(bar.right_items().iter()) {
            if item.always_visible {
                required += item.estimated_width();
            }
        }
        let optional_width: Pixels = bar
            .left_items()
            .iter()
            .chain(bar.right_items().iter())
            .filter(|item| !item.always_visible)
            .fold(px(0.0), |width, item| width + item.estimated_width());
        required + optional_width > viewport_width
    }

    fn control(
        id: impl Into<gpui::ElementId>,
        label: impl Into<gpui::SharedString>,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        let id: gpui::ElementId = id.into();
        let debug_id = id.to_string();
        div()
            .id(id)
            .debug_selector(move || debug_id.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(32.0))
            .h_full()
            .min_h(px(28.0))
            .text_size(px(16.0))
            .cursor_pointer()
            .child(label.into())
            .on_click(on_click)
    }

    fn items(items: &[BarItem], hidden: bool) -> impl IntoElement {
        let mut row = div().flex().flex_row().items_center().gap(px(4.0));
        for item in items {
            if hidden && !item.always_visible {
                continue;
            }
            let mut slot = div().flex().flex_none().items_center();
            if let Some(width) = item.width {
                slot = slot.w(width);
            }
            row = row.child(slot.child(item.view.clone()));
        }
        row
    }

    fn toggle(frame: &Frame, id: &'static str, label: &'static str, region: Region) -> AnyElement {
        let updater = frame.updater.clone();
        Self::control(id, label, move |_, _, cx| {
            updater.update(cx, |modules| {
                modules.toggle_panel(region);
                ((), true)
            });
        })
        .into_any_element()
    }

    fn overflow_button(
        frame: &Frame,
        icon: gpui::SharedString,
        text_color: gpui::Hsla,
    ) -> AnyElement {
        let updater = frame.updater.clone();
        let mut button = div()
            .id("greece-footing-overflow")
            .debug_selector(|| "greece-footing-overflow".to_string())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(32.0))
            .h_full()
            .cursor_pointer()
            .on_click(move |_, window, cx| Self::open_overflow(&updater, window, cx));
        if icon.is_empty() {
            button = button.child("…");
        } else {
            button = button.child(gpui::svg().path(icon).size(px(16.0)).text_color(text_color));
        }
        button.into_any_element()
    }

    /// Opens the overflow content and closes it again when focus leaves.
    fn open_overflow(updater: &crate::shell::kit::Updater, window: &mut Window, cx: &mut App) {
        let existing = updater
            .update(cx, |modules| {
                (
                    modules.footing.as_ref().and_then(|f| f.focus.clone()),
                    false,
                )
            })
            .flatten();
        let focus = existing.unwrap_or_else(|| cx.focus_handle());
        window.focus(&focus, cx);
        let guard = cx.new(|_| ());
        let closer = updater.clone();
        let subscription = guard.update(cx, |_, guard_cx| {
            guard_cx.on_focus_out(&focus, window, move |_, _, _, cx| {
                closer.update(cx, |modules| {
                    if let Some(footing) = modules.footing.as_mut() {
                        footing.close_overflow();
                    }
                    ((), true)
                });
            })
        });
        updater.update(cx, |modules| {
            if let Some(footing) = modules.footing.as_mut() {
                footing.overflow_open = true;
                footing.focus = Some(focus);
                footing.focus_guard = Some((guard, subscription));
            }
            ((), true)
        });
    }
}

impl Measured for FootingBar {
    fn insets(&self, _frame: &Frame) -> gpui::Edges<Pixels> {
        gpui::Edges {
            bottom: self.height(),
            ..Default::default()
        }
    }
}

impl ScreenAware for FootingBar {
    fn apply_screen(&mut self, screen: ScreenParts, _cx: &mut App) {
        let Some(content) = screen.footing else {
            return;
        };
        self.bar = content;
        self.close_overflow();
    }
}

impl FootingBar {
    fn left_section(&self, frame: &Frame, overflow_needed: bool) -> Div {
        let mut left = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(4.0));
        if self.has_left {
            left = left.child(Self::toggle(
                frame,
                "greece-bar-left-toggle",
                "◧",
                Region::Left,
            ));
        }
        if !self.overflow_open {
            left = left.child(Self::items(self.bar.left_items(), overflow_needed));
        }
        left
    }

    fn center_section(&self, app_width: AppWidth) -> Div {
        let bar = &self.bar;
        let mut center = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .min_w(bar.center_min_for(app_width))
            .px(px(8.0));
        if self.overflow_open {
            if let Some(overflow) = bar.overflow_content() {
                center = center.child(
                    greece_ui::ScrollArea::new("greece-scroll-footing")
                        .horizontal()
                        .keyboard(false)
                        .h_full()
                        .child(overflow.content.clone()),
                );
            }
        } else {
            center = center.child(Self::items(bar.center_items(), false));
        }
        center
    }

    fn right_section(&self, frame: &Frame, overflow_needed: bool, text_color: Hsla) -> Div {
        let bar = &self.bar;
        let mut right = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_end()
            .gap(px(4.0));
        if !self.overflow_open {
            right = right.child(Self::items(bar.right_items(), overflow_needed));
        }
        if overflow_needed {
            if let Some(overflow) = bar.overflow_content() {
                right = right.child(Self::overflow_button(
                    frame,
                    overflow.icon.path().clone(),
                    text_color,
                ));
            }
        }
        if self.has_right {
            right = right.child(Self::toggle(
                frame,
                "greece-bar-right-toggle",
                "◨",
                Region::Right,
            ));
        }
        right
    }
}

impl Rendered for FootingBar {
    fn render(&mut self, frame: &Frame, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        if !self.visible {
            return None;
        }
        let (footing_bg, text_color) = {
            let theme = cx.theme();
            (theme.footing, theme.text_primary)
        };
        let bar = &self.bar;
        let overflow_open = self.overflow_open;
        let app_width = frame.app_width;
        let viewport_width = window.viewport_size().width;
        let mut controls = px(0.0);
        if self.has_left {
            controls += px(32.0);
        }
        if self.has_right {
            controls += px(32.0);
        }
        let overflow_needed = self.overflow_needed(app_width, controls, viewport_width);

        let left = self.left_section(frame, overflow_needed);
        let center = self.center_section(app_width);
        let right = self.right_section(frame, overflow_needed, text_color);

        let mut footing = div()
            .id("greece-footing")
            .debug_selector(|| "greece-footing".to_string())
            .relative()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .w_full()
            .h(bar.inline_height())
            .px(px(8.0))
            .gap(px(8.0))
            .bg(footing_bg)
            .text_color(text_color)
            .child(left)
            .child(center)
            .child(right);
        if overflow_open {
            if let Some(focus) = self.focus.clone() {
                footing = footing.track_focus(&focus);
            }
        }
        Some(footing.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_without_content_or_panels() {
        let mut footing = FootingBar::bar();
        footing.sync(false, false);
        assert_eq!(footing.height(), px(0.0));
    }

    #[test]
    fn a_side_panel_shows_the_toggle_row() {
        let mut footing = FootingBar::bar();
        footing.sync(true, false);
        assert!(footing.height() > px(0.0));
    }

    #[test]
    fn toggles_can_be_turned_off() {
        let mut footing = FootingBar::bar().panel_toggles(false);
        footing.sync(true, true);
        assert_eq!(footing.height(), px(0.0));
    }
}
