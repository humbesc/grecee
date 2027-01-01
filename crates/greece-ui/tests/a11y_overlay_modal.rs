//! Accessibility test for the Modal component.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Role, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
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

struct Dismissable {
    focus: FocusHandle,
    count: Rc<Cell<u32>>,
    escape: bool,
}

impl Render for Dismissable {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.count.clone();
        div().relative().w(px(600.0)).h(px(400.0)).child(
            Modal::new("d", Msg::literal("Title"))
                .dismiss_on_escape(self.escape)
                .initial_focus(&self.focus)
                .child(div().id("inner").track_focus(&self.focus).child("Body"))
                .on_dismiss(move |_, _| count.set(count.get() + 1)),
        )
    }
}

fn dismissals(escape: bool) -> u32 {
    let mut cx = TestAppContext::single();
    let count = Rc::new(Cell::new(0));
    let c = count.clone();
    let window = cx.add_window(move |_, cx| Dismissable {
        focus: cx.focus_handle(),
        count: c,
        escape,
    });
    let mut vcx = VisualTestContext::from_window(window.into(), &cx);
    vcx.update(|window, cx| window.draw(cx).clear(cx));
    vcx.simulate_keystrokes("escape");
    count.get()
}

#[test]
fn escape_dismisses_once_when_allowed() {
    assert_eq!(dismissals(true), 1);
}

#[test]
fn escape_does_nothing_when_the_policy_forbids_it() {
    assert_eq!(dismissals(false), 0);
}
