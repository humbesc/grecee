//! Accessibility tests for the structure group.

use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window, div, px,
};
use greece_ui::blocks::Pressable as _;
use greece_ui::{
    Card, Fact, InfoCard, Msg, NavBar, NavBarItem, PageDots, SidePanel, Tab, TabBar, Tabs,
    a11y_lint, a11y_tree,
};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                Card::new("card")
                    .title(Msg::literal("Blue Hour"))
                    .on_click(|_, _, _| {}),
            )
            .child(
                Tabs::new("tabs")
                    .tab(Tab::new("a", Msg::literal("Songs")))
                    .tab(Tab::new("b", Msg::literal("Albums")))
                    .tab(Tab::new("c", Msg::literal("Locked")).disabled(true))
                    .selected(1)
                    .content(|_, _, _| "Body".into_any_element()),
            )
            .child(TabBar::new("bar").tab(Tab::new("x", Msg::literal("Only"))))
            .child(PageDots::new("dots", 3, 1))
            .child(
                InfoCard::new("info")
                    .title(Msg::literal("Details"))
                    .fact(Fact::new(Msg::literal("Length"), Msg::literal("3:42"))),
            )
            .child(
                div()
                    .h(px(200.0))
                    .child(NavBar::new(vec![NavBarItem::without_icon(
                        0,
                        Msg::literal("Home"),
                    )])),
            )
            .child(
                SidePanel::new("panel", px(200.0))
                    .on_resize(|_, _, _| {})
                    .child("Body"),
            )
    }
}

#[test]
fn structure_components_are_announced() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);
    for (role, label) in [
        (Role::Button, "Blue Hour"),
        (Role::TabList, "Tabs"),
        (Role::Tab, "Songs"),
        (Role::Tab, "Albums"),
        (Role::TabPanel, "Albums panel"),
        (Role::Button, "Page 2 of 3"),
        (Role::List, "Details"),
        (Role::ListItem, "Length: 3:42"),
        (Role::Navigation, "Navigation"),
        (Role::Button, "Home"),
        (Role::Complementary, "Side panel"),
        (Role::Splitter, "Resize panel"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    assert!(tree.find_by_author_id("card").is_some());
    let problems = a11y_lint(&tree);
    assert!(problems.is_empty(), "lint: {problems:?}");
}
