//! Accessibility tests for the interaction group.

use gpui::TestBackgroundExecutorExt as _;
use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, VisualTestContext,
    Window, div,
};
use greece_ui::{Draggable, DropTarget, LongPress, MenuItem, Msg, Swipe, a11y_lint, a11y_tree};

struct Host {
    focus: gpui::FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w(gpui::px(300.0))
            .child(
                DropTarget::<usize>::new("slot").child(
                    Draggable::new("item", 1usize)
                        .label(Msg::literal("Apples"))
                        .grip(true)
                        .on_nudge(|_, _, _| {})
                        .child("Apples"),
                ),
            )
            .child(
                Draggable::new("locked", 2usize)
                    .label(Msg::literal("Locked"))
                    .disabled(true)
                    .child("Locked"),
            )
            .child(
                LongPress::new("press")
                    .focus_handle(&self.focus)
                    .label(Msg::literal("Card"))
                    .menu_label(Msg::literal("Card actions"))
                    .item(MenuItem::new("press-share", Msg::literal("Share")))
                    .child("Hold"),
            )
            .child(
                Swipe::new("swipe")
                    .label(Msg::literal("Pages"))
                    .child("Page 1"),
            )
    }
}

#[test]
fn draggables_are_named_groups_and_focusable_only_with_a_keyboard_way() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, cx| Host {
        focus: cx.focus_handle(),
    });
    let tree = a11y_tree(window, &mut cx);

    let item = tree.find_by_author_id("item").expect("draggable node");
    assert_eq!(item.role(), Role::Group);
    assert_eq!(item.label(), Some("Apples"));

    let locked = tree.find_by_author_id("locked").expect("locked node");
    assert!(locked.is_disabled());

    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}

#[test]
fn long_press_and_swipe_are_named_groups() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, cx| Host {
        focus: cx.focus_handle(),
    });
    let tree = a11y_tree(window, &mut cx);

    let press = tree.find_by_author_id("press").expect("long press node");
    assert_eq!(press.role(), Role::Group);
    assert_eq!(press.label(), Some("Card"));

    let swipe = tree.find_by_author_id("swipe").expect("swipe node");
    assert_eq!(swipe.role(), Role::Group);
    assert_eq!(swipe.label(), Some("Pages"));
    assert!(
        tree.find_by_role_and_label(Role::Menu, "Card actions")
            .is_none()
    );
}

#[test]
fn the_context_menu_key_opens_the_long_press_menu() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, cx| Host {
        focus: cx.focus_handle(),
    });
    let mut vcx = VisualTestContext::from_window(window.into(), &cx);
    vcx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    let focus = window
        .read_with(&vcx, |host, _| host.focus.clone())
        .unwrap();
    vcx.update(|window, cx| window.focus(&focus, cx));
    vcx.simulate_keystrokes("shift-f10");
    vcx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    drop(vcx);
    let tree = a11y_tree(window, &mut cx);
    assert!(
        tree.focused_node().is_some(),
        "nothing focused in:\n{}",
        tree.summary()
    );
    assert!(
        tree.find_by_role_and_label(Role::Menu, "Card actions")
            .is_some(),
        "menu missing, focus on {:?}, in:\n{}",
        tree.focused_node().map(|n| n.label()),
        tree.summary()
    );
    assert!(
        tree.find_by_role_and_label(Role::MenuItem, "Share")
            .is_some()
    );
}

#[test]
fn escape_closes_the_long_press_menu_and_it_opens_again() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, cx| Host {
        focus: cx.focus_handle(),
    });
    let mut vcx = VisualTestContext::from_window(window.into(), &cx);
    let draw = |vcx: &mut VisualTestContext| {
        vcx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
    };
    draw(&mut vcx);
    let focus = window
        .read_with(&vcx, |host, _| host.focus.clone())
        .unwrap();
    vcx.update(|window, cx| window.focus(&focus, cx));
    let open_count = |vcx: &mut VisualTestContext| {
        draw(vcx);
        let tree = a11y_tree(window, vcx);
        usize::from(tree.find_by_role_and_label(Role::Menu, "Card actions").is_some())
    };
    for _ in 0..2 {
        vcx.simulate_keystrokes("shift-f10");
        assert_eq!(open_count(&mut vcx), 1, "menu should open");
        vcx.simulate_keystrokes("escape");
        // The menu fades out (design 6.6 Exit rule), so it stays in the tree until the exit
        // channel rests. Motion reads gpui's clock, which `advance_clock` moves.
        let mut left = open_count(&mut vcx);
        for _ in 0..40 {
            if left == 0 {
                break;
            }
            vcx.executor().advance_clock(std::time::Duration::from_millis(50));
            vcx.update(|window, _| window.refresh());
            vcx.run_until_parked();
            left = open_count(&mut vcx);
        }
        assert_eq!(left, 0, "escape should close");
        assert!(vcx.update(|window, _| focus.is_focused(window)), "focus returns to the target");
    }
}
