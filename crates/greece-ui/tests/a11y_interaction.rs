//! Accessibility tests for the interaction group.

use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window, div,
};
use greece_ui::{Draggable, DropTarget, LongPress, Msg, Swipe, a11y_lint, a11y_tree};

struct Host;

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
            .child(LongPress::new("press").child("Hold"))
            .child(Swipe::new("swipe").child("Page 1"))
    }
}

#[test]
fn draggables_are_named_groups_and_focusable_only_with_a_keyboard_way() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);

    let item = tree.find_by_author_id("item").expect("draggable node");
    assert_eq!(item.role(), Role::Group);
    assert_eq!(item.label(), Some("Apples"));

    let locked = tree.find_by_author_id("locked").expect("locked node");
    assert!(locked.is_disabled());

    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}
