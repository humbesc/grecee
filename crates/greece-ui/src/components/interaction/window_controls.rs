//! Window buttons in two styles.
//!
//! Responsibility: draw minimize, maximize (or restore) and close buttons
//! and report which one was pressed. By default a press acts on the window;
//! `on_press` replaces that, so a demo or a host can decide.
//!
//! Layer: sits on the client title bar (`title_bar` token). Styles: `Caption`
//! (full-height glyph buttons) and `TrafficLights` (three colored dots that
//! show a glyph while the group is hovered). States: default, hover, pressed,
//! focus-visible. Colors come from theme tokens only.
//!
//! Keyboard: Tab moves between buttons, Enter or Space presses one.
//!
//! ```ignore
//! WindowButtons::new("wc").style(WindowButtonStyle::TrafficLights);
//! ```

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Div, ElementId, Hsla, Pixels, Role, SharedString, Stateful, Window, WindowButton,
    WindowControlArea, div, px, transparent_black,
};

use crate::interactive::{Interaction, interactive};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

/// How the buttons look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowButtonStyle {
    /// Full-height rectangles with a glyph, as on Windows and Linux.
    #[default]
    Caption,
    /// Three colored dots; the glyph appears while the group is hovered.
    TrafficLights,
}

type PressHandler = Rc<dyn Fn(WindowButton, &mut Window, &mut App)>;

/// A set of window buttons.
#[derive(IntoElement)]
pub struct WindowButtons {
    id: ElementId,
    style: WindowButtonStyle,
    buttons: Vec<WindowButton>,
    maximized: bool,
    height: Option<Pixels>,
    width: Option<Pixels>,
    debug_prefix: Option<&'static str>,
    native_areas: bool,
    on_press: Option<PressHandler>,
}

impl WindowButtons {
    /// Creates all three buttons, in the `Caption` style.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: WindowButtonStyle::Caption,
            buttons: vec![
                WindowButton::Minimize,
                WindowButton::Maximize,
                WindowButton::Close,
            ],
            maximized: false,
            height: None,
            width: None,
            debug_prefix: None,
            native_areas: true,
            on_press: None,
        }
    }

    /// Picks the style.
    pub fn style(mut self, style: WindowButtonStyle) -> Self {
        self.style = style;
        self
    }

    /// Shows only these buttons, in this order.
    pub fn buttons(mut self, buttons: impl IntoIterator<Item = WindowButton>) -> Self {
        self.buttons = buttons.into_iter().collect();
        self
    }

    /// Shows the restore glyph and name on the maximize button.
    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    /// Height of a caption button. The default is the control height.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Width of a caption button. The default is the large control height.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Names each button `<prefix>-<minimize|maximize|close>` for layout tests.
    pub fn debug_prefix(mut self, prefix: &'static str) -> Self {
        self.debug_prefix = Some(prefix);
        self
    }

    /// Marks each button as a native window-control area. On by default;
    /// turn it off outside a real title bar.
    pub fn native_areas(mut self, native: bool) -> Self {
        self.native_areas = native;
        self
    }

    /// Replaces the default action (minimize, zoom, close the window).
    pub fn on_press(
        mut self,
        handler: impl Fn(WindowButton, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }
}

/// The glyph drawn for `button`.
pub fn window_button_glyph(button: WindowButton, maximized: bool) -> &'static str {
    match button {
        WindowButton::Minimize => "\u{2013}",
        WindowButton::Maximize if maximized => "\u{2750}",
        WindowButton::Maximize => "\u{25a1}",
        WindowButton::Close => "\u{00d7}",
    }
}

/// The message key naming `button` for assistive technology.
pub fn window_button_key(button: WindowButton, maximized: bool) -> &'static str {
    match button {
        WindowButton::Minimize => "greece-window-minimize",
        WindowButton::Maximize if maximized => "greece-window-restore",
        WindowButton::Maximize => "greece-window-maximize",
        WindowButton::Close => "greece-window-close",
    }
}

fn control_area(button: WindowButton) -> WindowControlArea {
    match button {
        WindowButton::Minimize => WindowControlArea::Min,
        WindowButton::Maximize => WindowControlArea::Max,
        WindowButton::Close => WindowControlArea::Close,
    }
}

fn default_action(button: WindowButton, window: &mut Window) {
    match button {
        WindowButton::Minimize => window.minimize_window(),
        WindowButton::Maximize => window.zoom_window(),
        WindowButton::Close => window.remove_window(),
    }
}

impl RenderOnce for WindowButtons {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let metrics = &theme.metrics;
        // The hover group name is built once per button set, not per frame.
        let name = self.id.clone();
        let group = window
            .use_keyed_state(
                (self.id.clone(), "group"),
                cx,
                move |_, _| -> SharedString { format!("{name}-group").into() },
            )
            .read(cx)
            .clone();
        let traffic = self.style == WindowButtonStyle::TrafficLights;
        let mut row = div()
            .id(self.id.clone())
            .role(Role::Group)
            .aria_label(Msg::key("greece-window-controls").resolve())
            .group(group.clone())
            .flex()
            .flex_row()
            .flex_none()
            .items_center();
        if traffic {
            row = row.gap(px(metrics.spacing_2)).px(px(metrics.spacing_2));
        }
        for button in self.buttons.iter().copied() {
            let interaction = Interaction {
                id: ElementId::NamedChild(
                    std::sync::Arc::new(self.id.clone()),
                    window_button_key(button, false).into(),
                ),
                role: Role::Button,
                label: Msg::key(window_button_key(button, self.maximized)).resolve(),
                disabled: false,
                focus: None,
                focusable: true,
            };
            let base = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .cursor_pointer();
            let mut element = if traffic {
                traffic_button(base, interaction, button, &theme, group.clone())
            } else {
                caption_button(base, interaction, button, &self, &theme)
            };
            if let Some(prefix) = self.debug_prefix {
                element = element.debug_selector(move || format!("{prefix}-{}", button.id()));
            }
            if self.native_areas {
                element = element.window_control_area(control_area(button));
            }
            let on_press = self.on_press.clone();
            element = element
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| match &on_press {
                    Some(handler) => handler(button, window, cx),
                    None => default_action(button, window),
                });
            row = row.child(element.child(window_button_glyph(button, self.maximized)));
        }
        row
    }
}

/// A colored dot that shows its glyph while the group is hovered.
fn traffic_button(
    base: Div,
    interaction: Interaction,
    button: WindowButton,
    theme: &Theme,
    group: SharedString,
) -> Stateful<Div> {
    let metrics = &theme.metrics;
    let dot = match button {
        WindowButton::Minimize => theme.warning,
        WindowButton::Maximize => theme.success,
        WindowButton::Close => theme.destructive,
    };
    let border_focused = theme.border_focused;
    interactive(
        base.size(px(metrics.icon_size_sm))
            .rounded(px(metrics.radius_full))
            .bg(dot)
            .border(px(metrics.border_width))
            .border_color(transparent_black())
            .text_size(px(metrics.font_size_xs))
            .text_color(transparent_black()),
        interaction,
    )
    .focus_visible(move |s| s.border_color(border_focused))
    .active(move |s| s.opacity(0.7))
    .group_hover(group, move |s| s.text_color(glyph_ink(dot)))
}

/// A full-height rectangle with a glyph; Close turns destructive on hover.
fn caption_button(
    base: Div,
    interaction: Interaction,
    button: WindowButton,
    buttons: &WindowButtons,
    theme: &Theme,
) -> Stateful<Div> {
    let metrics = &theme.metrics;
    let is_close = button == WindowButton::Close;
    let (hover, pressed) = if is_close {
        (theme.destructive, theme.destructive)
    } else {
        (theme.surface_hover, theme.surface_active)
    };
    let (close_fg, border_focused) = (theme.destructive_foreground, theme.border_focused);
    interactive(
        base.w(buttons.width.unwrap_or(px(metrics.control_height_lg)))
            .h(buttons.height.unwrap_or(px(metrics.control_height_md)))
            .border(px(metrics.border_width))
            .border_color(transparent_black())
            .text_size(px(metrics.font_size_md))
            .text_color(theme.text_primary),
        interaction,
    )
    .focus_visible(move |s| s.border_color(border_focused))
    .hover(move |s| {
        let s = s.bg(hover);
        if is_close { s.text_color(close_fg) } else { s }
    })
    .active(move |s| s.bg(pressed))
}

/// Dark glyph ink on a colored dot: the dot's own hue at low lightness.
fn glyph_ink(dot: Hsla) -> Hsla {
    Hsla {
        l: 0.2,
        a: 0.9,
        ..dot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maximize_switches_to_restore() {
        assert_eq!(
            window_button_key(WindowButton::Maximize, false),
            "greece-window-maximize"
        );
        assert_eq!(
            window_button_key(WindowButton::Maximize, true),
            "greece-window-restore"
        );
        assert_ne!(
            window_button_glyph(WindowButton::Maximize, true),
            window_button_glyph(WindowButton::Maximize, false)
        );
    }
}
