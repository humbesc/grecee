//! Buttons, toggles, sliders and text entry.

/// Like `crate::interactive::props!`, but the accessible name is a [`Msg`]
/// (a `&'static str` is a key, a `String` or `SharedString` is literal text).
/// Needs fields `disabled`, `aria_label: Option<Msg>`, `focus_handle` and
/// `style`; `delegate field` forwards to a field that has the same methods.
macro_rules! named_props {
    (delegate $inner:ident) => {
        /// Sets whether the control is disabled.
        pub fn disabled(mut self, disabled: bool) -> Self {
            self.$inner = self.$inner.disabled(disabled);
            self
        }

        /// Sets the accessible name.
        pub fn aria_label(mut self, label: impl Into<$crate::msg::Msg>) -> Self {
            self.$inner = self.$inner.aria_label(label);
            self
        }

        /// Tracks a caller-owned focus handle.
        pub fn focus_handle(mut self, focus_handle: &gpui::FocusHandle) -> Self {
            self.$inner = self.$inner.focus_handle(focus_handle);
            self
        }

        /// Adds semantic state styling on top of the active theme.
        pub fn style(mut self, style: impl Into<$crate::components::StateStyle>) -> Self {
            self.$inner = self.$inner.style(style);
            self
        }
    };
    () => {
        /// Sets whether the control is disabled.
        pub fn disabled(mut self, disabled: bool) -> Self {
            self.disabled = disabled;
            self
        }

        /// Sets the accessible name.
        pub fn aria_label(mut self, label: impl Into<$crate::msg::Msg>) -> Self {
            self.aria_label = Some(label.into());
            self
        }

        /// Tracks a caller-owned focus handle.
        pub fn focus_handle(mut self, focus_handle: &gpui::FocusHandle) -> Self {
            self.focus_handle = Some(focus_handle.clone());
            self
        }

        /// Adds semantic state styling on top of the active theme.
        pub fn style(mut self, style: impl Into<$crate::components::StateStyle>) -> Self {
            self.style = style.into();
            self
        }
    };
}

mod button;
mod button_style;
mod checkbox;
mod form;
mod icon_button;
mod input;
mod kbd;
mod otp;
mod radio;
mod slider;
mod split_button;
mod switch;
mod text_input;
mod toggle;

pub use button::{Button, ButtonShape, ButtonSize, ButtonVariant, button};
pub use checkbox::{Checkbox, checkbox};
pub use form::{Field, Form};
pub use icon_button::{IconButton, icon_button};
pub use kbd::Kbd;
pub use otp::OtpInput;
pub use radio::{Radio, RadioGroup};
pub use slider::{RangeSlider, Slider};
pub use split_button::SplitButton;
pub use switch::{Switch, switch};
pub use text_input::{TextInput, text_input};
