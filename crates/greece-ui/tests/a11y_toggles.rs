//! Accessibility tests for the toggles group.

use gpui::accesskit::Toggled;
use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window, div,
};
use greece_ui::blocks::Control as _;
use greece_ui::{Checkbox, Msg, Radio, RadioGroup, Switch, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(Checkbox::new("cb-on", true).label(Msg::literal("Checked")))
            .child(Checkbox::new("cb-off", false).label(Msg::literal("Unchecked")))
            .child(
                Checkbox::new("cb-mixed", false)
                    .indeterminate(true)
                    .label(Msg::literal("Some")),
            )
            .child(
                Checkbox::new("cb-disabled", false)
                    .disabled(true)
                    .label(Msg::literal("Locked")),
            )
            .child(Switch::new("sw", true).label(Msg::literal("Wi-Fi")))
            .child(Radio::new("solo", true).label(Msg::literal("Solo")))
            .child(
                RadioGroup::new("size", Some(1))
                    .label(Msg::literal("Size"))
                    .option(Msg::literal("Small"))
                    .option(Msg::literal("Medium"))
                    .disabled_option(Msg::literal("Large")),
            )
    }
}

#[test]
fn toggles_are_announced_with_state() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);
    let state = |id: &str| tree.find_by_author_id(id).and_then(|n| n.toggled());

    for (role, label) in [
        (Role::CheckBox, "Checked"),
        (Role::Switch, "Wi-Fi"),
        (Role::RadioButton, "Solo"),
        (Role::RadioButton, "Medium"),
        (Role::RadioGroup, "Size"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    assert_eq!(state("cb-on"), Some(Toggled::True));
    assert_eq!(state("cb-off"), Some(Toggled::False));
    assert_eq!(state("cb-mixed"), Some(Toggled::Mixed));
    assert_eq!(state("sw"), Some(Toggled::True));
    assert!(
        tree.find_by_author_id("cb-disabled")
            .is_some_and(|n| n.is_disabled())
    );
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}
