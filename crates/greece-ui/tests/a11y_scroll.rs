//! Accessibility tests for the scroll group.

use gpui::{
    Context, IntoElement, ParentElement, Render, Role, ScrollHandle, Styled, TestAppContext,
    VisualTestContext, Window, div, px,
};
use greece_ui::{ScrollArea, ScrollToTop, Scrollbar, ScrollbarMode, a11y_tree};

struct Host {
    handle: ScrollHandle,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(200.0))
            .child(
                ScrollArea::new("area")
                    .both()
                    .scrollbar(ScrollbarMode::Always)
                    .handle(&self.handle)
                    .h(px(100.0))
                    .w(px(100.0))
                    .child(div().w(px(400.0)).h(px(400.0))),
            )
            .child(Scrollbar::new("lone", &self.handle).mode(ScrollbarMode::Always))
            .child(ScrollToTop::new("top", &self.handle).after_rows(0.0))
    }
}

#[test]
fn scroll_area_and_bars_are_announced() {
    let mut cx = TestAppContext::single();
    let handle = ScrollHandle::new();
    let window = cx.add_window(|_, _| Host { handle });
    // First frame measures the viewport, the second sees it.
    {
        let mut vcx = VisualTestContext::from_window(window.into(), &cx);
        vcx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
    let tree = a11y_tree(window, &mut cx);
    for (role, label) in [
        (Role::ScrollView, "Scrollable region"),
        (Role::ScrollBar, "Vertical scroll bar"),
        (Role::ScrollBar, "Horizontal scroll bar"),
    ] {
        assert!(
            tree.contains_role_and_label(role, label),
            "missing {role:?} {label:?} in:\n{}",
            tree.summary()
        );
    }
    assert!(tree.find_by_author_id("area").is_some());
}
