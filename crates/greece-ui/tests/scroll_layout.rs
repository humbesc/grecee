//! Layout tests: a ScrollArea in a fixed parent shows its children and scrolls.

use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement, Render, ScrollHandle, Styled,
    TestAppContext, VisualTestContext, Window, div, point, px,
};
use greece_ui::ScrollArea;

struct Host {
    handle: ScrollHandle,
    /// 0: size_full in a sized parent, 1: flex_1 row child, 2: size_full in a flex_1 child.
    variant: u8,
}

fn area(handle: &ScrollHandle) -> ScrollArea {
    ScrollArea::new("area")
        .keyboard(false)
        .handle(handle)
        .child(
            div()
                .debug_selector(|| "content".into())
                .w_full()
                .h(px(1000.0)),
        )
}

impl Render for Host {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let parent = div().w(px(300.0)).h(px(200.0)).flex();
        match self.variant {
            0 => parent.child(area(&self.handle).size_full()),
            1 => parent.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(area(&self.handle).size_full()),
            ),
            _ => parent.flex_col().child(area(&self.handle).flex_1()),
        }
    }
}

fn check(variant: u8) {
    let mut cx = TestAppContext::single();
    let handle = ScrollHandle::new();
    let window = cx.add_window(|_, _| Host {
        handle: handle.clone(),
        variant,
    });
    let mut vcx = VisualTestContext::from_window(window.into(), &cx);
    for _ in 0..2 {
        vcx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        });
    }
    let b = vcx.debug_bounds("content").expect("content laid out");
    assert!(
        b.size.width > px(0.0) && b.size.height > px(0.0),
        "v{variant} content {b:?}"
    );
    let view = handle.bounds();
    assert_eq!(view.size.height, px(200.0), "v{variant} viewport {view:?}");
    assert!(
        handle.max_offset().y > px(0.0),
        "v{variant} max {:?}",
        handle.max_offset()
    );
    handle.set_offset(point(px(0.0), px(-100.0)));
    vcx.update(|w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
    });
    assert_eq!(handle.offset().y, px(-100.0));
}

#[test]
fn size_full_in_sized_parent() {
    check(0);
}
#[test]
fn size_full_in_flex_child() {
    check(1);
}
#[test]
fn flex_1_in_column() {
    check(2);
}
