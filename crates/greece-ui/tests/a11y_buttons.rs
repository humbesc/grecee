//! Accessibility tests for the buttons group.

use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Toggled, Window,
    div, px,
};
use greece_ui::{Button, ButtonVariant, IconButton, Kbd, Msg, SplitButton, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(400.0))
            .child(Button::new("plain", "Save").variant(ButtonVariant::Primary))
            .child(Button::new("off", "Off").disabled(true))
            .child(
                Button::bare("tog")
                    .label(Msg::literal("Bold"))
                    .toggled(true),
            )
            .child(
                Button::bare("exp")
                    .label(Msg::literal("Menu"))
                    .expanded(true),
            )
            .child(
                Button::bare("sel")
                    .label(Msg::literal("Item"))
                    .selected(true),
            )
            .child(
                Button::bare("tip")
                    .label(Msg::literal("Tipped"))
                    .tooltip(Msg::literal("Hint")),
            )
            .child(IconButton::new("icon", "icons/none.svg", "Home"))
            .child(SplitButton::new("split", Msg::literal("Send")).expanded(false))
            .child(Kbd::new("kbd", Msg::literal("Ctrl+K")))
    }
}

#[test]
fn buttons_are_announced() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);
    for (role, label) in [
        (Role::Button, "Save"),
        (Role::Button, "Home"),
        (Role::Button, "Send"),
        (Role::Button, "More options"),
        (Role::Group, "Ctrl plus K"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    let off = tree.find_by_author_id("off").expect("disabled button");
    assert!(off.is_disabled());
    let tog = tree.find_by_author_id("tog").expect("toggle button");
    assert_eq!(tog.toggled(), Some(Toggled::True));
    let exp = tree.find_by_author_id("exp").expect("expander");
    assert_eq!(exp.is_expanded(), Some(true));
    let sel = tree.find_by_author_id("sel").expect("selected");
    assert_eq!(sel.is_selected(), Some(true));
    assert!(
        tree.find_by_author_id("split-menu").is_some()
            || tree
                .find_by_role_and_label(Role::Button, "More options")
                .is_some()
    );
    assert_eq!(a11y_lint(&tree), Vec::<String>::new());
}
