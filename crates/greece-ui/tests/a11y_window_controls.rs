//! Accessibility tests for the window buttons.

use gpui::{Context, IntoElement, ParentElement, Render, Role, TestAppContext, Window, div};
use greece_ui::{WindowButtonStyle, WindowButtons, a11y_lint, a11y_tree};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(
                WindowButtons::new("caption")
                    .native_areas(false)
                    .maximized(true),
            )
            .child(
                WindowButtons::new("lights")
                    .style(WindowButtonStyle::TrafficLights)
                    .native_areas(false),
            )
    }
}

#[test]
fn buttons_have_role_and_names() {
    let mut cx = TestAppContext::single();
    let window = cx.add_window(|_, _| Host);
    let tree = a11y_tree(window, &mut cx);

    for name in ["Minimize", "Restore", "Close", "Maximize"] {
        let node = tree
            .find_by_role_and_label(Role::Button, name)
            .unwrap_or_else(|| panic!("missing {name:?} in:\n{}", tree.summary()));
        let _ = node;
    }
    assert!(a11y_lint(&tree).is_empty(), "{:?}", a11y_lint(&tree));
}
