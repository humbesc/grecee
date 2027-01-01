//! Accessibility test for the Modal component.

use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window, div, px,
};
use greece_ui::{Button, Modal, ModalSize, Msg, a11y_lint, a11y_tree};

struct Host {
    alert: bool,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().relative().w(px(600.0)).h(px(400.0)).child(
            Modal::new("m", Msg::literal("Discard changes?"))
                .size(ModalSize::Small)
                .alert(self.alert)
                .child("Your edits will be lost.")
                .action(Button::new("m-ok", "Discard")),
        )
    }
}

#[test]
fn modal_is_announced_as_a_labelled_dialog() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host { alert: false });
    let tree = a11y_tree(window, &mut cx);
    assert!(
        tree.contains_role_and_label(Role::Dialog, "Discard changes?"),
        "{}",
        tree.summary()
    );
    assert!(tree.contains_role_and_label(Role::Button, "Discard"));
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}

#[test]
fn alert_modal_uses_the_alert_dialog_role() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host { alert: true });
    let tree = a11y_tree(window, &mut cx);
    assert!(
        tree.contains_role_and_label(Role::AlertDialog, "Discard changes?"),
        "{}",
        tree.summary()
    );
}
