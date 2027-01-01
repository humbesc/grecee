//! Controlled text-input primitive.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, CursorStyle, ElementId, FocusHandle, KeyDownEvent, Role, SharedString, Window, div, px,
};

use crate::theme::ThemeContextExt as _;

use super::style::{StateStyle, apply_state_style};

type ChangeCallback = Rc<dyn Fn(String, &mut Window, &mut App)>;

/// A single-line, controlled text input.
///
/// The component never mutates its value directly. It computes the next value
/// and reports it through `on_change`; the application updates its state and
/// renders the input again.
#[derive(IntoElement)]
pub struct TextInput {
    id: ElementId,
    value: SharedString,
    placeholder: Option<SharedString>,
    label: Option<SharedString>,
    aria_label: Option<SharedString>,
    disabled: bool,
    focus_handle: Option<FocusHandle>,
    style: StateStyle,
    on_change: Option<ChangeCallback>,
    on_submit: Option<ChangeCallback>,
}

impl TextInput {
    /// Creates a text input with a stable id and the current controlled value.
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            placeholder: None,
            label: None,
            aria_label: None,
            disabled: false,
            focus_handle: None,
            style: StateStyle::new(),
            on_change: None,
            on_submit: None,
        }
    }

    /// Sets placeholder text shown when the value is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Sets a visible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Overrides the accessible name.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Sets whether the input is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Tracks a caller-owned focus handle.
    pub fn focus_handle(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    /// Adds semantic state styling on top of the active theme.
    pub fn style(mut self, style: impl Into<StateStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// Reports the next value after an edit.
    pub fn on_change(mut self, handler: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Alias for [`TextInput::on_change`].
    pub fn on_input(self, handler: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_change(handler)
    }

    /// Reports the current value when Enter is pressed.
    pub fn on_submit(mut self, handler: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }

    fn handle_key(
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut App,
        value: &SharedString,
        on_change: &Option<ChangeCallback>,
        on_submit: &Option<ChangeCallback>,
    ) {
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt {
            return;
        }

        match event.keystroke.key.as_str() {
            "enter" => {
                if let Some(on_submit) = on_submit {
                    on_submit(value.to_string(), window, cx);
                    cx.stop_propagation();
                }
            }
            "backspace" => {
                if let Some(on_change) = on_change {
                    let mut next = value.to_string();
                    next.pop();
                    on_change(next, window, cx);
                    cx.stop_propagation();
                }
            }
            "tab" | "escape" => {}
            _ => {
                if let Some(key_char) = event.keystroke.key_char.as_ref()
                    && !key_char.is_empty()
                    && let Some(on_change) = on_change
                {
                    let mut next = value.to_string();
                    next.push_str(key_char);
                    on_change(next, window, cx);
                    cx.stop_propagation();
                }
            }
        }
    }
}

impl RenderOnce for TextInput {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let id_string = self.id.to_string();
        let aria_label = self
            .aria_label
            .or_else(|| self.label.clone())
            .or_else(|| self.placeholder.clone())
            .unwrap_or_else(|| SharedString::from(id_string));
        let placeholder = self.placeholder;
        let value = self.value;
        let is_empty = value.is_empty();
        let accessibility_id = self.id.to_string();
        let theme_style = StateStyle::new()
            .default(
                gpui::StyleRefinement::default()
                    .bg(theme.surface)
                    .text_color(theme.text_primary)
                    .border_color(theme.border)
                    .rounded(px(metrics.radius_md))
                    .border(px(metrics.border_width))
                    .text_size(px(metrics.font_size_md)),
            )
            .hover(gpui::StyleRefinement::default().border_color(theme.border_focused))
            .pressed(gpui::StyleRefinement::default().border_color(theme.border_focused))
            .disabled(
                gpui::StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .text_color(theme.text_disabled)
                    .border_color(theme.border),
            );
        let state_style = theme_style.overlay(&self.style);

        let mut element = div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .min_h(px(metrics.control_height_md))
            .px(px(metrics.spacing_3))
            .py(px(metrics.spacing_2))
            .cursor(CursorStyle::IBeam)
            .role(Role::TextInput)
            .aria_label(aria_label)
            .aria_value(value.clone())
            .when_some(placeholder.clone(), |this, placeholder| {
                this.aria_placeholder(placeholder)
            });

        if let Some(focus_handle) = &self.focus_handle {
            element = element.track_focus(focus_handle);
        } else if !self.disabled {
            element = element.focusable().tab_stop(true);
        }

        element = apply_state_style(element, &state_style, self.disabled);

        if self.disabled {
            element = element.aria_disabled(true);
        } else if self.on_change.is_some() || self.on_submit.is_some() {
            let on_change = self.on_change.clone();
            let on_submit = self.on_submit.clone();
            let key_value = value.clone();
            element = element.on_key_down(move |event, window, cx| {
                Self::handle_key(event, window, cx, &key_value, &on_change, &on_submit);
            });
        }

        if let Some(label) = self.label {
            element = element.child(
                div()
                    .flex_none()
                    .pr(px(metrics.spacing_2))
                    .text_color(theme.text_secondary)
                    .child(label),
            );
        }

        let text_color = if self.disabled {
            theme.text_disabled
        } else if is_empty {
            theme.text_secondary
        } else {
            theme.text_primary
        };

        element.child(
            div()
                .flex_1()
                .overflow_hidden()
                .text_color(text_color)
                .child(if is_empty {
                    placeholder.unwrap_or_default()
                } else {
                    value
                }),
        )
    }
}

/// Convenience constructor for a controlled [`TextInput`].
pub fn text_input(id: impl Into<ElementId>, value: impl Into<SharedString>) -> TextInput {
    TextInput::new(id, value)
}
