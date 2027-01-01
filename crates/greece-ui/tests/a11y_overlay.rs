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
        (Role::Menu, "Menu"),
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

// Phase 3 (design 9.6): Popover and Popup on the Overlay level.

use gpui::{Entity, Modifiers, MouseButton, Styled as _, point, px};
use greece_ui::blocks::Overlay as _;

/// A caller that owns `open` for a controlled Popover.
struct Toggled {
    open: bool,
}

impl Render for Toggled {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Popover::new("reopen")
            .open(self.open)
            .aria_label(Msg::literal("Again"))
            .trigger(div().child("Trigger"))
            .content(div().child("Body"))
    }
}

fn draw(vcx: &mut VisualTestContext) {
    vcx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
}

fn set_open(view: &Entity<Toggled>, vcx: &mut VisualTestContext, open: bool) {
    view.update(vcx, |t, cx| {
        t.open = open;
        cx.notify();
    });
    draw(vcx);
}

#[test]
fn second_popover_opening_gets_fresh_state() {
    let mut cx = TestAppContext::single();
    let (view, vcx) = cx.add_window_view(|_, _| Toggled { open: true });
    let mut vcx = vcx.clone();
    draw(&mut vcx);
    let first = vcx.update(|window, cx| window.focused(cx)).expect("opening takes focus");
    set_open(&view, &mut vcx, false);
    vcx.update(|window, cx| window.blur(cx));
    set_open(&view, &mut vcx, true);
    let second = vcx.update(|window, cx| window.focused(cx)).expect("reopening takes focus");
    assert_ne!(first, second, "each opening has its own surface focus handle");
}

#[test]
fn open_true_equals_the_keyed_default() {
    let build = |controlled: bool| {
        let mut cx = TestAppContext::single();
        let mut p = Popover::new("same")
            .aria_label(Msg::literal("Same"))
            .trigger(div().child("T"))
            .content(div().child("B"));
        p = if controlled { p.open(true) } else { p.default_open(true) };
        greece_ui::a11y_tree_for_element(p, &mut cx).summary()
    };
    assert_eq!(build(true), build(false));
}

struct Menus;

impl Render for Menus {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Popup::new("again")
            .target(div().size(px(100.0)).child("Target"))
            .aria_label(Msg::literal("Again menu"))
            .item(MenuItem::new("a", Msg::literal("Rename")))
    }
}

#[test]
fn popup_reopens_with_a_fresh_menu() {
    let mut cx = TestAppContext::single();
    let (_, vcx) = cx.add_window_view(|_, _| Menus);
    let mut vcx = vcx.clone();
    draw(&mut vcx);
    let at = point(px(10.0), px(10.0));
    for _ in 0..2 {
        vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
        draw(&mut vcx);
        assert!(vcx.update(|window, cx| window.focused(cx)).is_some(), "menu takes focus");
        // Any click outside the menu, on the shield, closes it.
        vcx.simulate_click(point(px(300.0), px(300.0)), Modifiers::default());
        draw(&mut vcx);
    }
}

// Phase 3: Tooltip on the Overlay level.

use greece_ui::Tooltip;

struct Tipping {
    opened: std::rc::Rc<std::cell::Cell<u32>>,
}

impl Render for Tipping {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened.clone();
        Tooltip::with_id("tip-hover", Msg::literal("Again tip"))
            .delay(std::time::Duration::ZERO)
            .on_open_change(move |open, _| {
                if open {
                    opened.set(opened.get() + 1);
                }
            })
            .child(div().size(px(100.0)).child("Hover"))
    }
}

#[test]
fn tooltip_reopens_on_every_hover() {
    let opened = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut cx = TestAppContext::single();
    let seen = opened.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| Tipping { opened: seen });
    let mut vcx = vcx.clone();
    draw(&mut vcx);
    for n in 1..=2 {
        vcx.simulate_mouse_move(point(px(10.0), px(10.0)), None, Modifiers::default());
        draw(&mut vcx);
        assert_eq!(opened.get(), n, "hover {n} opens the tooltip");
        vcx.simulate_mouse_move(point(px(300.0), px(300.0)), None, Modifiers::default());
        draw(&mut vcx);
    }
}

#[test]
fn tooltip_open_true_equals_the_keyed_default() {
    let build = |controlled: bool| {
        let mut cx = TestAppContext::single();
        let mut t = Tooltip::with_id("same-tip", Msg::literal("Same")).child(div().child("T"));
        t = if controlled { t.open(true) } else { t.default_open(true) };
        greece_ui::a11y_tree_for_element(t, &mut cx).summary()
    };
    assert_eq!(build(true), build(false));
}
