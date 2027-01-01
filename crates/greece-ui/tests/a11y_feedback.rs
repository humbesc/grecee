//! Accessibility tests for the feedback group.

use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window, div, px,
};
use greece_ui::{
    Badge, EmptyState, FeedbackKind, Hint, Initials, Msg, Notice, Skeleton, Spinner, ToastCard,
    a11y_lint, a11y_tree,
};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                ToastCard::new("toast-ok", Msg::literal("Saved"))
                    .kind(FeedbackKind::Success)
                    .action(Msg::literal("Undo"), |_, _, _| {})
                    .on_dismiss(|_, _, _| {}),
            )
            .child(ToastCard::new("toast-bad", Msg::literal("Disk full")).kind(FeedbackKind::Error))
            .child(
                Notice::new("notice-warn", Msg::literal("Low battery")).kind(FeedbackKind::Warning),
            )
            .child(Notice::new("notice-info", Msg::literal("FYI")))
            .child(Badge::new("badge", Msg::literal("12")))
            .child(
                Badge::new("flag", Msg::literal("E"))
                    .flag()
                    .aria_label(Msg::literal("Explicit")),
            )
            .child(Skeleton::new("skeleton").width(px(80.0)))
            .child(Initials::new("initials", Msg::literal("Ada Lovelace")))
            .child(Spinner::new().id("spinner"))
            .child(EmptyState::new("empty").reason(Msg::literal("Add a song")))
            .child(Hint::new("hint", Msg::literal("More about this")))
    }
}

#[test]
fn feedback_is_announced_with_the_right_role_and_name() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);

    for (role, label) in [
        (Role::Status, "Success: Saved"),
        (Role::Alert, "Error: Disk full"),
        (Role::Alert, "Warning: Low battery"),
        (Role::Status, "Information: FYI"),
        (Role::Button, "Dismiss"),
        (Role::Button, "Undo"),
        (Role::Label, "12"),
        (Role::Label, "Explicit"),
        (Role::Image, "Ada Lovelace"),
        (Role::ProgressIndicator, "Loading…"),
        (Role::Group, "Nothing here"),
        (Role::Note, "More about this"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}
