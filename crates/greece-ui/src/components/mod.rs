//! Accessible, theme-driven UI primitives.

mod button;
mod checkbox;
mod focus_trap;
mod icon;
mod image;
mod label;
mod separator;
mod spinner;
mod style;
mod switch;
mod text_input;
mod tooltip;

pub use button::{Button, ButtonVariant, button};
pub use checkbox::{Checkbox, checkbox};
pub use focus_trap::FocusTrap;
pub use icon::{Icon, IconSource, icon};
pub use image::{Image, image};
pub use label::{Label, label};
pub use separator::{Separator, separator};
pub use spinner::{Spinner, spinner};
pub use style::{ControlState, StateStyle};
pub use switch::{Switch, switch};
pub use text_input::{TextInput, text_input};
pub use tooltip::{Tooltip, tooltip};

/// Alias matching the naming used by some component collections.
pub type Input = TextInput;

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{ObjectFit, Orientation, px};

    #[test]
    fn builder_methods_chain_for_all_optional_fields() {
        let _ = Button::new("save", "Save")
            .icon("icons/save.svg")
            .variant(ButtonVariant::Destructive)
            .disabled(true)
            .aria_label("Save document")
            .style(StateStyle::new())
            .text_color(gpui::rgb(0x123456).into())
            .on_click(|_, _, _| {});

        let _ = TextInput::new("name", "Ada")
            .placeholder("Name")
            .label("Name")
            .aria_label("Name")
            .disabled(true)
            .style(StateStyle::new())
            .on_change(|_, _, _| {})
            .on_submit(|_, _, _| {});

        let _ = Checkbox::new("agree", true)
            .label("Agree")
            .aria_label("Agree to terms")
            .disabled(true)
            .style(StateStyle::new())
            .on_change(|_, _, _| {});

        let _ = Switch::new("notifications", false)
            .label("Notifications")
            .aria_label("Notifications")
            .disabled(true)
            .style(StateStyle::new())
            .on_toggle(|_, _, _| {});

        let _ = Icon::new("icons/star.svg")
            .id("star")
            .size(px(16.0))
            .color(gpui::rgb(0xabcdef).into())
            .alt("Star");

        let _ = Image::new("image.png")
            .id("image")
            .width(px(20.0))
            .height(px(10.0))
            .object_fit(ObjectFit::Cover)
            .alt("Example");

        let _ = Label::new("Status")
            .id("status")
            .color(gpui::rgb(0x111111).into())
            .size(px(14.0))
            .bold();

        let _ = Separator::new()
            .id("separator")
            .orientation(Orientation::Vertical)
            .length(px(20.0))
            .aria_label("Divider");

        let _ = Spinner::new()
            .id("spinner")
            .size(px(20.0))
            .label("Loading")
            .show_label(true);

        let _ = Tooltip::new("Help")
            .id("tooltip")
            .child("Trigger")
            .open(true)
            .delay(std::time::Duration::from_millis(20))
            .aria_label("Help tooltip");

        let _ = FocusTrap::new("trap")
            .active(false)
            .child("First")
            .children(["Second", "Third"])
            .on_escape(|_, _| {});
    }
}
