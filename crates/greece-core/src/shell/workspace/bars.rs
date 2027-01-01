//! Bars helpers for [`WorkspaceShell`].

use crate::room::AppWidth;
use gpui::{
    App, Context, InteractiveElement, IntoElement, ParentElement, Pixels,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::super::Region;
use super::WorkspaceShell;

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

    pub(super) fn open_overflow(&mut self, top: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (focus, subscription) = if top {
            self.top_overflow_open = true;
            let focus = self
                .top_focus
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            self.top_focus_subscription = None;
            (focus, true)
        } else {
            self.bottom_overflow_open = true;
            let focus = self
                .bottom_focus
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            self.bottom_focus_subscription = None;
            (focus, false)
        };
        window.focus(&focus, cx);
        let next_subscription = cx.on_focus_out(&focus, window, move |shell, _, _, cx| {
            if top {
                shell.top_overflow_open = false;
                shell.top_focus_subscription = None;
            } else {
                shell.bottom_overflow_open = false;
                shell.bottom_focus_subscription = None;
            }
            cx.notify();
        });
        if subscription {
            self.top_focus_subscription = Some(next_subscription);
        } else {
            self.bottom_focus_subscription = Some(next_subscription);
        }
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

    pub(super) fn render_bar_region(
        &self,
        region: Region,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let top = region == Region::Top;
        if top && !self.bar_top_visible || !top && !self.bar_bottom_visible {
            return None;
        }
        let bar = if top { &self.top_bar } else { &self.bottom_bar };
        let overflow_open = if top {
            self.top_overflow_open
        } else {
            self.bottom_overflow_open
        };
        let app_width = self.app_width;
        let viewport_width = window.viewport_size().width;
        let has_left_toggle = !top && self.regions.contains_key(&Region::Left);
        let has_right_toggle = !top && self.regions.contains_key(&Region::Right);
        let mut shell_controls_width = px(0.0);
        if top {
            shell_controls_width += px(64.0);
        } else {
            if has_left_toggle {
                shell_controls_width += px(32.0);
            }
            if has_right_toggle {
                shell_controls_width += px(32.0);
            }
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
        if top {
            let (can_back, can_forward) = crate::shell::router_navigation(cx);
            left = left
                .child(Self::render_bar_control(
                    "greece-bar-back",
                    "‹",
                    can_back,
                    |_, _, cx| {
                        let _ = crate::routing::back(cx);
                    },
                ))
                .child(Self::render_bar_control(
                    "greece-bar-forward",
                    "›",
                    can_forward,
                    |_, _, cx| {
                        let _ = crate::routing::forward(cx);
                    },
                ));
        } else if has_left_toggle {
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
                center = center.child(overflow.content.clone());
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
                    .id(if top {
                        "greece-bar-top-overflow"
                    } else {
                        "greece-bar-bottom-overflow"
                    })
                    .debug_selector(|| {
                        if top {
                            "greece-bar-top-overflow".to_string()
                        } else {
                            "greece-bar-bottom-overflow".to_string()
                        }
                    })
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w(px(32.0))
                    .h_full()
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| {
                            shell.open_overflow(top, window, cx);
                        });
                    });
                if icon.is_empty() {
                    button = button.child("…");
                } else {
                    button = button.child(
                        gpui::svg()
                            .path(icon)
                            .size(px(16.0))
                            .text_color(gpui::rgb(0xe8e8ed)),
                    );
                }
                right = right.child(button);
            }
        }
        if !top && has_right_toggle {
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

        let mut bar_element = div()
            .id(if top {
                "greece-top-bar"
            } else {
                "greece-bottom-bar"
            })
            .debug_selector(|| {
                if top {
                    "greece-top-bar".to_string()
                } else {
                    "greece-bottom-bar".to_string()
                }
            })
            .relative()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .w_full()
            .h(bar.inline_height())
            .px(px(8.0))
            .gap(px(8.0))
            .bg(gpui::rgb(0x24242b))
            .text_color(gpui::rgb(0xe8e8ed))
            .child(left)
            .child(center)
            .child(right);
        if overflow_open {
            let focus = if top {
                self.top_focus.clone()
            } else {
                self.bottom_focus.clone()
            };
            if let Some(focus) = focus {
                bar_element = bar_element.track_focus(&focus);
            }
        }
        Some(bar_element)
    }
}
