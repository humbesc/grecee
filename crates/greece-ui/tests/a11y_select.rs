//! Accessibility tests for the selects group (dropdown, menu button, option card).

use gpui::accesskit::Toggled;
use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window, div,
};
use greece_ui::blocks::Control as _;
use greece_ui::{Dropdown, MenuButton, Msg, OptionCard, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                Dropdown::new("size", Some(1))
                    .label(Msg::literal("Size"))
                    .option(Msg::literal("Small"))
                    .option(Msg::literal("Medium")),
            )
            .child(
                Dropdown::new("empty", None)
                    .label(Msg::literal("Empty"))
                    .option(Msg::literal("One")),
            )
            .child(
                Dropdown::new("locked", Some(0))
                    .label(Msg::literal("Locked"))
                    .option(Msg::literal("One"))
                    .disabled(true),
            )
            .child(
                MenuButton::new("sort", Msg::literal("Sort by"), Some(0))
                    .option(Msg::literal("Name")),
            )
            .child(
                OptionCard::new("soft", Msg::literal("Soft"), true)
                    .description(Msg::literal("Round corners"))
                    .in_set(1, 2),
            )
            .child(OptionCard::new("sharp", Msg::literal("Sharp"), false).in_set(2, 2))
            .child(OptionCard::new("off", Msg::literal("Off"), false).disabled(true))
    }
}

#[test]
fn selects_are_announced_with_state() {
    greece_ui::i18n::register_ftl("en-US", include_str!("../locales/en-US/select.ftl"))
        .expect("select.ftl parses");
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);

    for (role, label) in [
        (Role::ComboBox, "Size"),
        (Role::ComboBox, "Empty"),
        (Role::ComboBox, "Sort by"),
        (Role::RadioButton, "Soft"),
        (Role::RadioButton, "Sharp"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    let node = |id: &str| tree.find_by_author_id(id).expect(id);
    assert_eq!(node("size").value(), Some("Medium"));
    assert_eq!(node("size").is_expanded(), Some(false));
    assert_eq!(node("empty").placeholder(), Some("Select…"));
    assert!(node("locked").is_disabled());
    assert_eq!(node("soft").toggled(), Some(Toggled::True));
    assert_eq!(node("sharp").toggled(), Some(Toggled::False));
    // AccessKit counts positions from 0.
    assert_eq!(node("soft").position_in_set(), Some(0));
    assert_eq!(node("soft").size_of_set(), Some(2));
    assert_eq!(node("soft").description(), Some("Round corners"));
    assert!(node("off").is_disabled());
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}
