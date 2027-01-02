//! Tabs panel swap (design 9.9): during a swap both panels are built, after it
//! only one; with reduced motion the swap is instant.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{Context, Entity, IntoElement, ParentElement, Render, TestAppContext, VisualTestContext, Window, div};
use greece_ui::motion::set_reduce_motion;
use greece_ui::{Msg, Tab, Tabs};

struct Host {
    selected: usize,
    builds: Rc<Cell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let builds = self.builds.clone();
        div().child(
            Tabs::new("tabs")
                .tab(Tab::new("a", Msg::literal("A")))
                .tab(Tab::new("b", Msg::literal("B")))
                .selected(self.selected)
                .content(move |key, _, _| {
                    builds.set(builds.get() + 1);
                    div().child(key.clone()).into_any_element()
                }),
        )
    }
}

fn host(app: &mut TestAppContext, reduce: bool) -> (Entity<Host>, VisualTestContext, Rc<Cell<usize>>) {
    let builds = Rc::new(Cell::new(0));
    let b = builds.clone();
    let (view, mut cx) = app.add_window_view(move |_, _| Host { selected: 0, builds: b });
    cx.update(|_, cx| set_reduce_motion(cx, reduce));
    draw(&mut cx);
    (view, cx, builds)
}

/// Draws one frame; `run_until_parked` alone renders nothing in a test window.
fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

fn choose_b(view: &Entity<Host>, cx: &mut VisualTestContext) {
    view.update(cx, |h, cx| {
        h.selected = 1;
        cx.notify();
    });
    draw(cx);
}

#[test]
fn swap_builds_both_panels_then_one() {
    let mut app = TestAppContext::single();
    let (view, mut cx, builds) = host(&mut app, false);
    builds.set(0);
    choose_b(&view, &mut cx);
    assert_eq!(builds.get(), 2, "incoming and outgoing panel during the swap");
    // ContentSwitch reads the wall clock (`Instant`), so wait in real time, then render
    // once to let the channel rest.
    // Each frame moves the channel by at most 0.1 s, so draw several frames.
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(100));
        draw(&mut cx);
    }
    builds.set(0);
    draw(&mut cx);
    assert_eq!(builds.get(), 1, "one panel once the swap rests");
}

#[test]
fn reduced_motion_swaps_at_once() {
    let mut app = TestAppContext::single();
    let (view, mut cx, builds) = host(&mut app, true);
    builds.set(0);
    choose_b(&view, &mut cx);
    assert_eq!(builds.get(), 1);
}
