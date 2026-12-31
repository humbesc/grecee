//! Accessible, theme-driven UI primitives.

mod button;
mod checkbox;
mod container;
mod focus_trap;
mod icon;
mod icon_button;
mod image;
mod label;
mod nav_bar;
mod separator;
mod spinner;
mod style;
mod switch;
mod text_input;
mod tooltip;

pub use button::{Button, ButtonVariant, button};
pub use checkbox::{Checkbox, checkbox};
pub use container::Container;
pub use focus_trap::FocusTrap;
pub use icon::{Icon, IconSource, icon};
pub use icon_button::{IconButton, icon_button};
pub use image::{Image, image};
pub use label::{Label, label};
pub use nav_bar::{NavBar, NavBarGroup, NavBarItem, nav_bar};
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
    use gpui::{ObjectFit, Orientation, ParentElement, Styled, px};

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

    #[test]
    fn container_and_navigation_primitives_chain_common_styles() {
        let _ = Container::row()
            .gap(px(8.0))
            .p(px(12.0))
            .items_center()
            .justify_between()
            .bg(gpui::rgb(0x123456))
            .rounded(px(4.0))
            .child("Left")
            .child("Right");
        let _ = Container::column()
            .size_full()
            .border_1()
            .border_color(gpui::rgb(0xabcdef))
            .child("Body");

        let _ = IconButton::new("nav-home", "icons/home.svg", "Home")
            .size(px(32.0))
            .disabled(false)
            .on_click(|_, _, _| {});

        let _ = NavBar::new(vec![
            NavBarItem::new(0, "Home", "icons/home.svg").group("Main"),
            NavBarItem::new(1, "Settings", "icons/settings.svg").group("Main"),
        ])
        .active(Some(0))
        .collapsed(true)
        .on_activate(|_, _, _| {});
    }
}
