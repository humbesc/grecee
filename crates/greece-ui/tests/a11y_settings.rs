//! Accessibility tests for the appearance settings panel.

use gpui::{Context, IntoElement, Render, Role, TestAppContext, Window};
use greece_ui::{AppearanceSettings, AppearanceSettingsPanel, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        AppearanceSettingsPanel::new("settings", AppearanceSettings::default())
            .on_change(|_, _, _| {})
    }
}

#[test]
fn every_row_is_a_labeled_group_and_controls_are_named() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);

    for label in [
        "Appearance",
        "Theme",
        "Interface scale",
        "Corner rounding",
        "Row size",
        "Window opacity",
        "Frosted surfaces",
        "Reduce motion",
        "Animation speed",
    ] {
        assert!(
            tree.find_by_role_and_label(Role::Group, label).is_some(),
            "missing group {label:?} in:\n{}",
            tree.summary()
        );
    }

    let scale = tree
        .find_by_role_and_label(Role::Slider, "Interface scale")
        .expect("scale slider");
    assert_eq!(scale.numeric_value(), Some(1.0));
    assert_eq!(scale.min_numeric_value(), Some(0.5));
    assert_eq!(scale.max_numeric_value(), Some(2.0));

    // The window is not transparent in a test, so opacity is disabled.
    let opacity = tree
        .find_by_role_and_label(Role::Slider, "Window opacity")
        .expect("opacity slider");
    assert!(opacity.is_disabled());

    assert!(
        tree.find_by_role_and_label(Role::Button, "Smaller")
            .is_some(),
        "{}",
        tree.summary()
    );
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}
