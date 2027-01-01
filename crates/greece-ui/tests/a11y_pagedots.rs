//! Keyboard tests for PageDots: one tab stop, arrows, Home and End.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Mutex;

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement,
    TestAppContext, VisualTestContext, Window, div,
};
use greece_ui::PageDots;

/// The locale is process-wide, so the tests take turns.
static LOCALE: Mutex<()> = Mutex::new(());

struct Host {
    page: Rc<Cell<usize>>,
    count: usize,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.page.clone();
        div()
            .child(
                PageDots::new("dots", self.count, self.page.get()).on_select(
                    move |p, window, _| {
                        page.set(p);
                        window.refresh();
                    },
                ),
            )
            .child(div().id("after").focusable().tab_stop(true).child("after"))
    }
}

fn settle(visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();
}

fn press(visual: &mut VisualTestContext, keys: &str) {
    visual.simulate_keystrokes(keys);
    settle(visual);
}

fn setup(
    cx: &mut TestAppContext,
    count: usize,
    start: usize,
) -> (Rc<Cell<usize>>, VisualTestContext) {
    let page = Rc::new(Cell::new(start));
    let p = page.clone();
    let (_, mut visual) = cx.add_window_view(move |_, _| Host { page: p, count });
    settle(&mut visual);
    // A bare test window binds no Tab key, so move focus as that binding would.
    visual.update(|window, cx| window.focus_next(cx));
    settle(&mut visual);
    (page, visual)
}

#[test]
fn group_is_one_tab_stop_on_the_current_dot() {
    let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
    let mut cx = TestAppContext::single();
    let (page, mut visual) = setup(&mut cx, 5, 2);
    press(&mut visual, "right");
    assert_eq!(
        page.get(),
        3,
        "Tab lands on the current dot, Right picks the next"
    );
    visual.update(|window, cx| window.focus_next(cx));
    settle(&mut visual);
    press(&mut visual, "left");
    assert_eq!(
        page.get(),
        3,
        "a second Tab leaves the group, so Left is not ours"
    );
}

#[test]
fn arrows_home_and_end_pick_pages() {
    let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
    let mut cx = TestAppContext::single();
    let (page, mut visual) = setup(&mut cx, 20, 10);
    press(&mut visual, "right right");
    assert_eq!(page.get(), 12);
    press(&mut visual, "left");
    assert_eq!(page.get(), 11);
    press(&mut visual, "home");
    assert_eq!(page.get(), 0);
    press(&mut visual, "left");
    assert_eq!(page.get(), 0);
    press(&mut visual, "end");
    assert_eq!(page.get(), 19);
    press(&mut visual, "right");
    assert_eq!(page.get(), 19);
}

#[test]
fn rtl_locale_swaps_left_and_right() {
    let _turn = LOCALE.lock().unwrap_or_else(|e| e.into_inner());
    greece_ui::i18n::register_ftl("ar", "greece-page-dots-label = x").expect("ftl parses");
    greece_ui::i18n::set_locale("ar").expect("locale parses");
    let mut cx = TestAppContext::single();
    let (page, mut visual) = setup(&mut cx, 5, 2);
    press(&mut visual, "left");
    assert_eq!(page.get(), 3, "in RTL, Left picks the next page");
    press(&mut visual, "right");
    assert_eq!(page.get(), 2, "in RTL, Right picks the previous page");
    greece_ui::i18n::set_locale("en-US").expect("locale parses");
}
