//! Surface helpers keep their children in the accessibility tree and
//! `Themed` shows its theme to the child.

use std::sync::{Arc, Mutex};

use gpui::{
    App, AppContext as _, Context, Hsla, IntoElement, Render, Role, TestAppContext, Window, div,
    prelude::*,
};
use greece_ui::surface::{Glass as _, Occluder, Smooth as _, Themed};
use greece_ui::{Button, Theme, ThemeContextExt as _, ThemeState, a11y_tree};

/// Records the accent color the theme has while this element renders.
#[derive(IntoElement)]
struct Probe(Arc<Mutex<Option<Hsla>>>);

impl RenderOnce for Probe {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        *self.0.lock().unwrap() = Some(cx.theme().accent);
        div()
    }
}

struct Surfaces(Arc<Mutex<Option<Hsla>>>);

impl Render for Surfaces {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .glass(cx)
                    .smooth(gpui::px(8.0))
                    .child(Button::new("in-glass", "Glass button")),
            )
            .child(Occluder::new("shield").child(Button::new("in-shield", "Shield button")))
            .child(Themed::new(Theme::dark(), Probe(self.0.clone())))
    }
}

#[test]
fn children_stay_reachable_and_themed_swaps_the_theme() {
    let mut cx = TestAppContext::single();
    cx.update(|cx| cx.set_global(ThemeState::new(Theme::light())));
    let seen = Arc::new(Mutex::new(None));
    let view = cx.new(|_| Surfaces(seen.clone()));
    let tree = a11y_tree(view, &mut cx);

    for label in ["Glass button", "Shield button"] {
        assert!(
            tree.contains_role_and_label(Role::Button, label),
            "missing {label:?} in:\n{}",
            tree.summary()
        );
    }
    assert_eq!(*seen.lock().unwrap(), Some(Theme::dark().accent));
    cx.update(|cx| assert_eq!(cx.theme().accent, Theme::light().accent));
}
