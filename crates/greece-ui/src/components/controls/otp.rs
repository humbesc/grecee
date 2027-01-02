//! Fixed-length one-time-code input.
//!
//! Responsibility: show a fixed-length code as N single-character slots.
//! Typed characters go through the shared helpers in `input`. The value is controlled, like [`TextInput`](super::TextInput).
//! The whole input is one tab stop and one accessibility node.
//!
//! ```ignore
//! OtpInput::new("code", self.code.clone(), 6)
//!     .on_change(|code, _window, _cx| { /* store it */ })
//!     .on_complete(|code, _window, _cx| { /* all six slots are full */ });
//! ```
//!
//! Keys: a typed character fills the next slot (focus moves on by itself);
//! `backspace` empties the last filled slot; `ctrl-v` (`cmd-v` on macOS)
//! spreads pasted text over the slots. Characters that do not fit the
//! character set are ignored.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ElementId, Role, SharedString, Window, div, px};
use greece_macros::Block;

use super::input::clipboard_text;
use crate::blocks::{ControlData, FieldData, FieldVariant};
use crate::components::style::{StateStyle, apply_state_style};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

type CodeCallback = Rc<dyn Fn(String, &mut Window, &mut App)>;

/// Which characters a slot accepts.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Charset {
    #[default]
    Digits,
    Alphanumeric,
}

impl Charset {
    fn accepts(self, c: char) -> bool {
        match self {
            Charset::Digits => c.is_ascii_digit(),
            Charset::Alphanumeric => c.is_alphanumeric(),
        }
    }
}

/// `current` with `input` added: characters that fit are appended, up to `len`.
fn accept(current: &str, input: &str, len: usize, charset: Charset) -> String {
    let mut next = current.to_owned();
    let room = len.saturating_sub(next.chars().count());
    next.extend(input.chars().filter(|c| charset.accepts(*c)).take(room));
    next
}

/// The element id of slot `index`: a named child of the input id, so two inputs never collide.
fn slot_id(id: &ElementId, index: usize) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(id.clone()), format!("slot-{index}").into())
}

/// A controlled one-time-code input.
#[derive(IntoElement, Block)]
#[block(level = FieldBox)]
pub struct OtpInput {
    base: FieldData,
    value: SharedString,
    len: usize,
    charset: Charset,
    label: Option<Msg>,
    on_change: Option<CodeCallback>,
    on_complete: Option<CodeCallback>,
}

impl OtpInput {
    /// Creates an input of `len` slots showing `value`. Digits only by default.
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>, len: usize) -> Self {
        let mut base = FieldData::new(ControlData::new(id, Role::TextInput));
        // The slots draw the focus mark; the row itself has no ring.
        base.control.ring = false;
        Self {
            base,
            value: value.into(),
            len: len.max(1),
            charset: Charset::default(),
            label: None,
            on_change: None,
            on_complete: None,
        }
    }

    /// Accepts letters and digits instead of digits only.
    pub fn alphanumeric(mut self) -> Self {
        self.charset = Charset::Alphanumeric;
        self
    }

    /// Sets the accessible name message. The default is "One-time code".
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Reports the next code after every edit.
    pub fn on_change(mut self, handler: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Reports the code once every slot is full.
    pub fn on_complete(
        mut self,
        handler: impl Fn(String, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_complete = Some(Rc::new(handler));
        self
    }
}

impl OtpInput {
    /// The style of one slot in each state.
    fn slot_style(&self, theme: &Theme) -> StateStyle {
        let metrics = &theme.metrics;
        StateStyle::new()
            .default(
                gpui::StyleRefinement::default()
                    .bg(match self.base.variant {
                        FieldVariant::Ground => theme.control_quiet,
                        FieldVariant::Surface => theme.surface,
                    })
                    .text_color(theme.text_primary)
                    .border_color(if self.base.invalid {
                        theme.destructive
                    } else {
                        theme.border
                    })
                    .rounded(px(metrics.radius_md))
                    .border(px(metrics.border_width))
                    .text_size(px(metrics.font_size_lg)),
            )
            .disabled(
                gpui::StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .text_color(theme.text_disabled),
            )
            .overlay(&self.base.control.states)
    }
}

/// The code after the key press `stroke`, or `None` when the key is not for the code.
fn next_code(
    stroke: &gpui::Keystroke,
    value: &str,
    len: usize,
    charset: Charset,
    cx: &mut App,
) -> Option<String> {
    if stroke.key == "backspace" {
        let mut text = value.to_string();
        text.pop();
        Some(text)
    } else if (stroke.modifiers.control || stroke.modifiers.platform) && stroke.key == "v" {
        Some(accept(
            value,
            &clipboard_text(cx).unwrap_or_default(),
            len,
            charset,
        ))
    } else if stroke.modifiers.control || stroke.modifiers.platform || stroke.modifiers.alt {
        None
    } else {
        let typed = stroke.key_char.as_deref()?;
        Some(accept(value, typed, len, charset))
    }
}

impl RenderOnce for OtpInput {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let metrics = &theme.metrics;
        self.base.control.own_focus = true;
        let focus = self
            .base
            .control
            .focus_handle(window, cx)
            .expect("own_focus is set");
        let focused = focus.is_focused(window) && !self.base.control.disabled;
        let name = self
            .base
            .control
            .name
            .clone()
            .or(self.label.clone())
            .or(self.base.named_by_field.clone())
            .unwrap_or_else(|| Msg::key("greece-otp-label"))
            .resolve();
        let chars: Vec<char> = self.value.chars().take(self.len).collect();
        let active = chars.len().min(self.len - 1);
        let (len, charset) = (self.len, self.charset);
        let value = self.value.clone();

        let slot_style = self.slot_style(&theme);

        self.base.control.focus = Some(focus);
        self.base.control.name = Some(name.into());
        let mut root = self
            .base
            .control
            .wire(
                div().flex().flex_row().gap(px(metrics.spacing_2)),
                window,
                cx,
            )
            .aria_value(self.value.clone());

        if !self.base.control.disabled
            && let Some(on_change) = self.on_change.clone()
        {
            let on_complete = self.on_complete.clone();
            root = root.on_key_down(move |event, window, cx| {
                let Some(next) = next_code(&event.keystroke, &value, len, charset, cx) else {
                    return;
                };
                cx.stop_propagation();
                if *value == *next {
                    return;
                }
                let complete = next.chars().count() == len;
                on_change(next.clone(), window, cx);
                if complete && let Some(on_complete) = &on_complete {
                    on_complete(next, window, cx);
                }
            });
        }

        let slot_size = px(metrics.control_height_lg);
        let focus_color = theme.focus_ring;
        root.children((0..len).map(|index| {
            let shown = chars.get(index).map(char::to_string).unwrap_or_default();
            let slot = div()
                .id(slot_id(&self.base.control.id, index))
                .flex()
                .items_center()
                .justify_center()
                .size(slot_size)
                .when(focused && index == active, |this| {
                    this.border_color(focus_color)
                })
                .child(shown);
            apply_state_style(slot, &slot_style, self.base.control.disabled)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_only_and_capped() {
        assert_eq!(accept("12", "a3-4", 6, Charset::Digits), "1234");
        assert_eq!(accept("1234", "56789", 6, Charset::Digits), "123456");
        assert_eq!(accept("123456", "7", 6, Charset::Digits), "123456");
    }

    #[test]
    fn slot_ids_differ_by_index_and_input() {
        let (a, b): (ElementId, ElementId) = ("a".into(), "b".into());
        assert_ne!(slot_id(&a, 0), slot_id(&a, 1));
        assert_ne!(slot_id(&a, 0), slot_id(&b, 0));
        assert_eq!(slot_id(&a, 2), slot_id(&a, 2));
    }

    #[test]
    fn alphanumeric_accepts_letters() {
        assert_eq!(accept("", "a-1 b", 4, Charset::Alphanumeric), "a1b");
    }
}

impl super::form::FieldControl for OtpInput {
    fn named_by_field(mut self, label: Msg) -> Self {
        if self.base.named_by_field.is_none() {
            self.base.named_by_field = Some(label);
        }
        self
    }
}
