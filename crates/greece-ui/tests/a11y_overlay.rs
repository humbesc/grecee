//! Accessibility tests for the overlay group (menu, popover, popup, tooltip).

use gpui::{
    Context, IntoElement, ParentElement, Render, Role, TestAppContext, VisualTestContext, Window,
    div,
};
use greece_ui::{Menu, MenuItem, Msg, Placement, Popover, Popup, Tipped, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(
                Menu::new("menu")
                    .heading(Msg::literal("File"))
                    .item(
                        MenuItem::new("open", Msg::literal("Open"))
                            .shortcut(Msg::literal("Ctrl+O")),
                    )
                    .item(MenuItem::new("wrap", Msg::literal("Wrap lines")).checked(true))
                    .item(MenuItem::new("save", Msg::literal("Save")).disabled(true))
                    .separator()
                    .item(
                        MenuItem::new("more", Msg::literal("More"))
                            .submenu_item(MenuItem::new("sub-a", Msg::literal("Sub item"))),
                    ),
            )
            .child(
                Popover::new("pop")
                    .open(true)
                    .placement(Placement::BottomStart)
                    .aria_label(Msg::literal("Filters"))
                    .trigger(div().child("Trigger"))
                    .content(div().child("Body")),
            )
            .child(
                Popup::new("ctx")
                    .target(div().child("Target"))
                    .item(MenuItem::new("ctx-a", Msg::literal("Rename"))),
            )
            .child(
                div()
                    .child("Hover me")
                    .tipped("tip", Msg::literal("Helpful hint"))
                    .open(true),
            )
    }
}

#[test]
fn overlays_are_announced() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    {
        let mut vcx = VisualTestContext::from_window(window.into(), &cx);
        vcx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
    let tree = a11y_tree(window, &mut cx);
    for (role, label) in [
        (Role::Menu, "greece-overlay-menu-label"),
        (Role::MenuItem, "Open"),
        (Role::MenuItemCheckBox, "Wrap lines"),
        (Role::MenuItem, "Save"),
        (Role::MenuItem, "More"),
        (Role::Dialog, "Filters"),
        (Role::Tooltip, "Helpful hint"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    assert!(tree.find_by_author_id("open").is_some());
}
