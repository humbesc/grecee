//! Accessibility tests for the formatting group.

use std::time::Duration;

use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window, div,
};
use greece_ui::{Clock, DurationTotal, Msg, Tabular, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(Clock::new("elapsed", Duration::from_secs(3725)))
            .child(DurationTotal::new("length", Duration::from_secs(61)))
            .child(Tabular::new(Msg::literal("1,234")).id("count"))
    }
}

#[test]
fn clock_and_duration_are_read_as_words() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);

    let clock = tree.find_by_author_id("elapsed").expect("clock node");
    assert_eq!(clock.role(), Role::Label);
    assert_eq!(clock.label(), Some("1 hour, 2 minutes, 5 seconds"));
    let total = tree.find_by_author_id("length").expect("duration node");
    assert_eq!(total.label(), Some("1 minute, 1 second"));
    assert_eq!(
        tree.find_by_author_id("count").and_then(|n| n.label()),
        Some("1,234")
    );
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}
