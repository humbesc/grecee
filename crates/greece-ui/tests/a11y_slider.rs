//! Accessibility tests for the slider group.

use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window, div,
};
use greece_ui::{Msg, RangeSlider, Slider, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w(gpui::px(300.0))
            .child(
                Slider::new("vol", 40.0)
                    .label(Msg::literal("Volume"))
                    .range(0.0, 100.0)
                    .step(5.0)
                    .on_change(|_, _, _| {}),
            )
            .child(
                Slider::new("locked", 10.0)
                    .label(Msg::literal("Locked"))
                    .range(0.0, 100.0)
                    .disabled(true),
            )
            .child(
                RangeSlider::new("price", 20.0, 70.0)
                    .label(Msg::literal("Price"))
                    .range(0.0, 100.0)
                    .on_change(|_, _, _, _| {}),
            )
    }
}

#[test]
fn sliders_are_announced_with_value_and_bounds() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);

    let vol = tree.find_by_author_id("vol").expect("volume slider node");
    assert_eq!(vol.role(), Role::Slider);
    assert_eq!(vol.label(), Some("Volume"));
    assert_eq!(vol.numeric_value(), Some(40.0));
    assert_eq!(vol.min_numeric_value(), Some(0.0));
    assert_eq!(vol.max_numeric_value(), Some(100.0));
    assert_eq!(vol.numeric_value_step(), Some(5.0));

    assert!(
        tree.find_by_author_id("locked")
            .is_some_and(|n| n.is_disabled())
    );

    for (label, value) in [("Price, minimum", 20.0), ("Price, maximum", 70.0)] {
        let node = tree
            .find_by_role_and_label(Role::Slider, label)
            .unwrap_or_else(|| panic!("missing {label:?} in:\n{}", tree.summary()));
        assert_eq!(node.numeric_value(), Some(value));
    }
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}
