//! Accessibility tests for the text entry group.

use gpui::{
    AppContext as _, Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext,
    Window, div,
};
use greece_ui::blocks::{Control as _, FieldBox as _};
use greece_ui::{Field, Form, Msg, OtpInput, TextInput, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(gpui::px(400.0)).child(
            Form::new("form")
                .child(
                    Field::new(
                        "email-field",
                        TextInput::new("email", "ada@example.org")
                            .label(Msg::literal("Email"))
                            .clearable()
                            .on_change(|_, _, _| {}),
                    )
                    .label(Msg::literal("Email"))
                    .hint(Msg::literal("We never share it"))
                    .required(true),
                )
                .child(
                    TextInput::new("bio", "one\ntwo")
                        .multiline(3)
                        .aria_label("Bio"),
                )
                .child(
                    TextInput::new("off", "")
                        .aria_label("Locked")
                        .disabled(true),
                )
                .child(OtpInput::new("code", "12", 6).on_change(|_, _, _| {})),
        )
    }
}

#[test]
fn text_entry_is_announced() {
    let mut cx = TestAppContext::single();
    let view = cx.new(|_| Host);
    let tree = a11y_tree(view, &mut cx);
    for (role, label) in [
        (Role::Form, "Form"),
        (Role::Group, "Email"),
        (Role::TextInput, "Email"),
        (Role::MultilineTextInput, "Bio"),
        (Role::TextInput, "Locked"),
        (Role::TextInput, "One-time code"),
        (Role::Button, "Clear"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    let locked = tree.find_by_author_id("off").expect("disabled input");
    assert!(locked.is_disabled());
    let lint = a11y_lint(&tree);
    assert!(lint.is_empty(), "lint: {lint:?}");
}
