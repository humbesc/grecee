use gpui::{
    AnyView, App as GpuiApp, Decorations, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, SharedString, StatefulInteractiveElement, Styled, WindowButton,
    WindowControlArea, WindowControls, div, px,
};
use greece_ui::{Container, ThemeContextExt};

use crate::app::resize::window_controls_inset;
use crate::shell::TitleBarOptions;

pub(super) const TITLE_BAR_CONTROL_WIDTH: Pixels = px(44.0);
pub(super) const DEFAULT_CLIENT_TITLE_BAR_HEIGHT: Pixels = px(32.0);
/// Optional left, center, and right views rendered inside the client title bar.
#[derive(Clone, Default)]
pub struct TitleBarContent {
    pub left: Option<AnyView>,
    pub center: Option<AnyView>,
    pub right: Option<AnyView>,
}

pub(super) fn client_title_bar_height(options: TitleBarOptions) -> Pixels {
    options.height.unwrap_or(DEFAULT_CLIENT_TITLE_BAR_HEIGHT)
}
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

pub(super) fn window_control_available(button: WindowButton, controls: WindowControls) -> bool {
    match button {
        WindowButton::Minimize => controls.minimize,
        WindowButton::Maximize => controls.maximize,
        WindowButton::Close => true,
    }
}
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
fn title_bar_slot(view: AnyView) -> impl IntoElement {
    div()
        .flex_none()
        .h_full()
        .flex()
        .items_center()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(view)
}

fn window_button(
    button: WindowButton,
    fg: Hsla,
    hover_bg: Hsla,
    active_bg: Hsla,
    font_size: Pixels,
) -> impl IntoElement {
    let (label, control_area) = match button {
        WindowButton::Minimize => ("\u{2013}", WindowControlArea::Min),
        WindowButton::Maximize => ("\u{25a1}", WindowControlArea::Max),
        WindowButton::Close => ("\u{00d7}", WindowControlArea::Close),
    };

    div()
        .id(button.id())
        .debug_selector(|| format!("greece-titlebar-{}", button.id()))
        .w(TITLE_BAR_CONTROL_WIDTH)
        .h_full()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .text_size(font_size)
        .text_color(fg)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .window_control_area(control_area)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, _| match button {
            WindowButton::Minimize => window.minimize_window(),
            WindowButton::Maximize => window.zoom_window(),
            WindowButton::Close => window.remove_window(),
        })
        .child(label)
}

fn window_controls_row(
    controls: WindowControls,
    fg: Hsla,
    hover_bg: Hsla,
    active_bg: Hsla,
    font_size: Pixels,
) -> impl IntoElement {
    let mut buttons = Container::row().flex_none().h_full();
    for button in available_window_buttons(controls) {
        buttons = buttons.child(window_button(button, fg, hover_bg, active_bg, font_size));
    }
    buttons
}
pub(super) fn client_title_bar_visible(decorations: Decorations, options: TitleBarOptions) -> bool {
    matches!(decorations, Decorations::Client { .. }) && !options.hide && !options.controls_only
}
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

pub(super) fn controls_only_overlay(
    options: TitleBarOptions,
    controls: WindowControls,
    decorations: Decorations,
    cx: &GpuiApp,
) -> impl IntoElement {
    let theme = cx.theme();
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
            theme.text_primary,
            theme.surface_hover,
            theme.surface_active,
            px(theme.metrics.font_size_md),
        ))
}
