//! Footing row helpers for [`WorkspaceShell`].

use crate::room::AppWidth;
use gpui::{
    div, px, App, Context, InteractiveElement, IntoElement, ParentElement, Pixels,
    StatefulInteractiveElement, Styled, Window,
};

use super::super::Region;
use super::WorkspaceShell;
use greece_ui::ThemeContextExt;

impl WorkspaceShell {
    pub(super) fn bar_overflow_needed(
        &self,
        bar: &crate::bar::BarContent,
        app_width: AppWidth,
        shell_controls_width: Pixels,
        viewport_width: Pixels,
    ) -> bool {
        let mut required = bar.center_min_for(app_width)
            + shell_controls_width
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

    pub(super) fn open_overflow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.footing_overflow_open = true;
        let focus = self
            .footing_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        window.focus(&focus, cx);
        self.footing_focus_subscription =
            Some(cx.on_focus_out(&focus, window, move |shell, _, _, cx| {
                shell.footing_overflow_open = false;
                shell.footing_focus_subscription = None;
                cx.notify();
            }));
        cx.notify();
    }

    pub(super) fn render_bar_control(
        id: impl Into<gpui::ElementId>,
        label: impl Into<gpui::SharedString>,
        enabled: bool,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        let id: gpui::ElementId = id.into();
        let debug_id = id.to_string();
        let mut control = div()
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
            .child(label.into());
        if enabled {
            control = control.on_click(on_click);
        } else {
            control = control.opacity(0.4);
        }
        control
    }

    pub(super) fn render_bar_items(
        items: &[crate::bar::BarItem],
        hidden: bool,
    ) -> impl IntoElement {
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

    /// Height of the footing row, or zero when it is not shown.
    pub(super) fn footing_height(&self) -> Pixels {
        if self.footing_visible {
            self.footing_bar.inline_height()
        } else {
            px(0.0)
        }
    }

    /// Renders the footing row at the bottom of the shell.
    ///
    /// The row holds the screen's footing content plus the shell's Left and
    /// Right panel toggles.
    pub(super) fn render_footing(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if !self.footing_visible {
            return None;
        }
        let (footing_bg, text_color) = {
            let theme = cx.theme();
            (theme.footing, theme.text_primary)
        };
        let bar = &self.footing_bar;
        let overflow_open = self.footing_overflow_open;
        let app_width = self.app_width;
        let viewport_width = window.viewport_size().width;
        let has_left_toggle = self.regions.contains_key(&Region::Left);
        let has_right_toggle = self.regions.contains_key(&Region::Right);
        let mut shell_controls_width = px(0.0);
        if has_left_toggle {
            shell_controls_width += px(32.0);
        }
        if has_right_toggle {
            shell_controls_width += px(32.0);
        }
        let overflow_needed =
            self.bar_overflow_needed(bar, app_width, shell_controls_width, viewport_width);
        let mut left = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(4.0));
        if has_left_toggle {
            let shell = cx.weak_entity();
            left = left.child(Self::render_bar_control(
                "greece-bar-left-toggle",
                "◧",
                true,
                move |_, _, cx| {
                    let _ = shell.update(cx, |shell, cx| {
                        shell.toggle_panel(Region::Left);
                        cx.notify();
                    });
                },
            ));
        }
        if !overflow_open {
            left = left.child(Self::render_bar_items(bar.left_items(), overflow_needed));
        }

        let mut center = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .min_w(bar.center_min_for(app_width))
            .px(px(8.0));
        if overflow_open {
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
            center = center.child(Self::render_bar_items(bar.center_items(), false));
        }

        let mut right = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_end()
            .gap(px(4.0));
        if !overflow_open {
            right = right.child(Self::render_bar_items(bar.right_items(), overflow_needed));
        }
        if overflow_needed {
            if let Some(overflow) = bar.overflow_content() {
                let shell = cx.weak_entity();
                let icon = overflow.icon.path().clone();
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
                    .on_click(move |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| {
                            shell.open_overflow(window, cx);
                        });
                    });
                if icon.is_empty() {
                    button = button.child("…");
                } else {
                    button =
                        button.child(gpui::svg().path(icon).size(px(16.0)).text_color(text_color));
                }
                right = right.child(button);
            }
        }
        if has_right_toggle {
            let shell = cx.weak_entity();
            right = right.child(Self::render_bar_control(
                "greece-bar-right-toggle",
                "◨",
                true,
                move |_, _, cx| {
                    let _ = shell.update(cx, |shell, cx| {
                        shell.toggle_panel(Region::Right);
                        cx.notify();
                    });
                },
            ));
        }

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
            if let Some(focus) = self.footing_focus.clone() {
                footing = footing.track_focus(&focus);
            }
        }
        Some(footing)
    }
}
