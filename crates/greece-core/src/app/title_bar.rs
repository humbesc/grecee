//! The client-drawn title bar: a draggable strip with optional left, center and
//! right views, and the space reserved for the window buttons.

use gpui::{
    AnyView, App as GpuiApp, Decorations, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, SharedString, Styled, WindowButton, WindowControlArea, WindowControls,
    div, px,
};
use greece_ui::{Container, ThemeContextExt, WindowButtons};

use crate::app::resize::window_controls_inset;
use crate::shell::TitleBarOptions;

/// Width of one window button (minimize, maximize or close).
pub(super) const TITLE_BAR_CONTROL_WIDTH: Pixels = px(44.0);
/// Title bar height used when `TitleBarOptions::height` is `None`.
pub(super) const DEFAULT_CLIENT_TITLE_BAR_HEIGHT: Pixels = px(32.0);

/// Optional left, center, and right views rendered inside the client title bar.
#[derive(Clone, Default)]
pub struct TitleBarContent {
    /// Shown at the left edge. When `None`, the window title is drawn instead.
    pub left: Option<AnyView>,
    /// Shown after the left drag spacer, with a second spacer after it.
    pub center: Option<AnyView>,
    /// Shown just before the window buttons.
    pub right: Option<AnyView>,
}

/// The title bar height: the option when set, else the default.
pub(super) fn client_title_bar_height(options: TitleBarOptions) -> Pixels {
    options.height.unwrap_or(DEFAULT_CLIENT_TITLE_BAR_HEIGHT)
}

/// The window buttons this platform offers, in display order.
pub(super) fn available_window_buttons(
    controls: WindowControls,
) -> impl Iterator<Item = WindowButton> {
    [
        WindowButton::Minimize,
        WindowButton::Maximize,
        WindowButton::Close,
    ]
    .into_iter()
    .filter(move |button| window_control_available(*button, controls))
}

/// Whether `button` is offered. Close is always available.
pub(super) fn window_control_available(button: WindowButton, controls: WindowControls) -> bool {
    match button {
        WindowButton::Minimize => controls.minimize,
        WindowButton::Maximize => controls.maximize,
        WindowButton::Close => true,
    }
}
/// A flexible strip that moves the window on drag and maximizes on double click.
fn title_bar_drag_spacer(id: &'static str) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .flex_1()
        .min_w_0()
        .h_full()
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count == 2 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        })
}
/// Wraps a caller view so clicks on it do not start a window drag.
fn title_bar_slot(view: AnyView) -> impl IntoElement {
    div()
        .flex_none()
        .h_full()
        .flex()
        .items_center()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(view)
}

/// The window buttons, sized to the bar.
fn window_controls_row(
    controls: WindowControls,
    maximized: bool,
    height: Pixels,
) -> impl IntoElement {
    WindowButtons::new("greece-window-buttons")
        .buttons(available_window_buttons(controls))
        .maximized(maximized)
        .width(TITLE_BAR_CONTROL_WIDTH)
        .height(height)
        .debug_prefix("greece-titlebar")
}
/// Whether the client title bar is drawn: client decorations and not hidden.
pub(super) fn client_title_bar_visible(decorations: Decorations, options: TitleBarOptions) -> bool {
    matches!(decorations, Decorations::Client { .. }) && !options.hide && !options.controls_only
}
/// The full-width title bar, with its drag regions and reserved button space.
pub(super) fn client_title_bar(
    title: SharedString,
    content: TitleBarContent,
    options: TitleBarOptions,
    controls: WindowControls,
    decorations: Decorations,
    cx: &GpuiApp,
) -> impl IntoElement {
    let theme = cx.theme();

    let mut bar = Container::row()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(client_title_bar_height(options))
        .items_center()
        .bg(theme.surface)
        .border_b(px(theme.metrics.border_width))
        .border_color(theme.border)
        .text_size(px(theme.metrics.font_size_sm))
        .text_color(theme.text_primary);

    // Left slot (falls back to draggable window title)
    if let Some(left) = content.left {
        bar = bar.child(title_bar_slot(left));
    } else {
        bar = bar.child(
            div()
                .flex_none()
                .h_full()
                .flex()
                .items_center()
                .px(theme.metrics.spacing_px(3))
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(MouseButton::Left, |event, window, _| {
                    if event.click_count == 2 {
                        window.titlebar_double_click();
                    } else {
                        window.start_window_move();
                    }
                })
                .child(title),
        );
    }

    // Left flexible drag spacer
    bar = bar.child(title_bar_drag_spacer("greece-titlebar-drag"));

    // Center slot + right flexible drag spacer
    if let Some(center) = content.center {
        bar = bar
            .child(title_bar_slot(center))
            .child(title_bar_drag_spacer("greece-titlebar-drag-right"));
    }

    // Right slot
    if let Some(right) = content.right {
        bar = bar.child(title_bar_slot(right));
    }

    // The OS-style window buttons are drawn by `controls_only_overlay`, above
    // the resize handles. Reserve their space here.
    if !options.integrated_controls {
        bar = bar.child(div().flex_none().h_full().w(TITLE_BAR_CONTROL_WIDTH
            * available_window_buttons(controls).count()
            + window_controls_inset(decorations).1));
    }

    // Keeps the debug selector intact since Container does not implement InteractiveElement
    div()
        .debug_selector(|| "greece-titlebar".to_string())
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(client_title_bar_height(options))
        .child(bar)
}

/// Only the window buttons, at the top-right corner, above the resize handles.
pub(super) fn controls_only_overlay(
    options: TitleBarOptions,
    controls: WindowControls,
    decorations: Decorations,
    _cx: &GpuiApp,
) -> impl IntoElement {
    let (top_inset, right_inset) = window_controls_inset(decorations);
    let width = TITLE_BAR_CONTROL_WIDTH * available_window_buttons(controls).count();

    div()
        .debug_selector(|| "greece-controls-only".to_string())
        .absolute()
        .top(top_inset)
        .right(right_inset)
        .w(width)
        .h(client_title_bar_height(options) - top_inset)
        .flex()
        .flex_row()
        .items_center()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(window_controls_row(
            controls,
            false, // shortcut: restore glyph needs the window; pass it in from root.rs
            client_title_bar_height(options) - top_inset,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controls(minimize: bool, maximize: bool) -> WindowControls {
        WindowControls {
            fullscreen: false,
            maximize,
            minimize,
            window_menu: false,
        }
    }

    #[test]
    fn height_uses_the_option_or_the_default() {
        let mut options = TitleBarOptions::default();
        assert_eq!(client_title_bar_height(options), DEFAULT_CLIENT_TITLE_BAR_HEIGHT);
        options.height = Some(px(40.0));
        assert_eq!(client_title_bar_height(options), px(40.0));
    }

    #[test]
    fn buttons_follow_the_platform_and_close_always_stays() {
        let all: Vec<_> = available_window_buttons(controls(true, true)).collect();
        assert_eq!(
            all,
            [WindowButton::Minimize, WindowButton::Maximize, WindowButton::Close]
        );
        let none: Vec<_> = available_window_buttons(controls(false, false)).collect();
        assert_eq!(none, [WindowButton::Close]);
        let some: Vec<_> = available_window_buttons(controls(false, true)).collect();
        assert_eq!(some, [WindowButton::Maximize, WindowButton::Close]);
    }
}
