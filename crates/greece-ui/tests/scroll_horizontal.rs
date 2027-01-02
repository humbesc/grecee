//! A horizontal scroll area with wide content shows a horizontal scrollbar.

use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement, Render, ScrollHandle, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};
use gpui::TestBackgroundExecutorExt as _;
use greece_ui::{ScrollArea, ScrollbarMode};

struct Host {
    handle: ScrollHandle,
    both: bool,
}

impl Render for Host {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let area = ScrollArea::new("area")
            .scrollbar(ScrollbarMode::Always)
            .handle(&self.handle)
            .w(px(220.0))
            .h(px(140.0));
        let area = if self.both {
            area.both()
        } else {
            area.horizontal()
        };
        // Same shape as the gallery demo: a column of fixed-width rows.
        div().child(
            area.child(
                div()
                    .flex()
                    .flex_col()
                    .children((0..4).map(|_| div().flex_none().w(px(520.0)).child("row"))),
            ),
        )
    }
}

fn check(both: bool) {
    let mut cx = TestAppContext::single();
    let handle = ScrollHandle::new();
    let window = cx.add_window(|_, _| Host {
        handle: handle.clone(),
        both,
    });
    let mut vcx = VisualTestContext::from_window(window.into(), &cx);
    // The bar fades in on gpui's clock, so advance it and give it frames.
    for _ in 0..12 {
        vcx.executor().advance_clock(std::time::Duration::from_millis(60));
        vcx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        });
    }
    assert!(
        handle.max_offset().x > px(0.0),
        "max {:?}",
        handle.max_offset()
    );
    let tree = greece_ui::a11y_tree(window, &mut cx);
    assert!(
        tree.find_by_author_id("area-h-bar").is_some(),
        "{}",
        tree.summary()
    );
    assert!(
        vcx.debug_bounds("area-h-bar-thumb")
            .is_some_and(|b| b.size.width > px(0.0)),
        "no horizontal thumb"
    );
}

#[test]
fn horizontal_area_has_a_thumb() {
    check(false);
}
#[test]
fn both_area_has_a_horizontal_thumb() {
    check(true);
}
