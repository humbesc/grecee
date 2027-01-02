//! Tests of the p7a follow-up adoptions: scrollbar thumb drag (DragValue), LongPress hold
//! (Delay), OtpInput slots and the TabBar "more" keyed state. They use the gpui test clock.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Context, MouseButton, Point, Pixels, Render, Role, ScrollHandle, TestAppContext,
    VisualTestContext, Window, div, point, px,
};
use greece_ui::testing::A11yTree;
use greece_ui::{LongPress, OtpInput, ScrollArea, Scrollbar, ScrollbarMode, Tab, TabBar, Msg};

fn settle(visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    visual.run_until_parked();
}

fn tree(visual: &mut VisualTestContext) -> A11yTree {
    visual.simulate_accessibility_activation();
    settle(visual);
    let update = visual.update(|window, _| {
        window.last_a11y_tree_update().cloned().expect("tree after a draw")
    });
    A11yTree::new(update)
}

/// The center of node `find` and its size, in logical pixels.
fn center_of(visual: &mut VisualTestContext, find: impl Fn(&A11yTree) -> Option<(f64, f64, f64, f64)>) -> (Point<Pixels>, f32) {
    let t = tree(visual);
    let (x0, y0, x1, y1) = find(&t).unwrap_or_else(|| panic!("node missing in:\n{}", t.summary()));
    // AccessKit bounds are in device pixels.
    let scale = f64::from(visual.update(|window, _| window.scale_factor()));
    (
        point(px(((x0 + x1) / 2.0 / scale) as f32), px(((y0 + y1) / 2.0 / scale) as f32)),
        ((y1 - y0) / scale) as f32,
    )
}

// ---------------------------------------------------------------- scrollbar thumb drag

struct ScrollHost {
    handle: ScrollHandle,
}

impl Render for ScrollHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(200.0)).child(
            ScrollArea::new("area")
                .scrollbar(ScrollbarMode::Always)
                .handle(&self.handle)
                .h(px(100.0))
                .w(px(100.0))
                .child(div().w(px(80.0)).h(px(400.0))),
        )
    }
}

/// The scroll offset after dragging the thumb by `delta` pixels matches the old formula:
/// `delta * max / (track - thumb)`, with the thumb never shorter than 24px.
#[test]
fn thumb_drag_moves_the_offset_like_before() {
    let mut app = TestAppContext::single();
    let handle = ScrollHandle::new();
    let h = handle.clone();
    let (_, mut visual) = app.add_window_view(move |_, _| ScrollHost { handle: h });
    settle(&mut visual);
    let (_, track) = center_of(&mut visual, |t| {
        t.find_by_role_and_label(Role::ScrollBar, "Vertical scroll bar")
            .and_then(|n| n.bounds())
            .map(|b| (b.x0, b.y0, b.x1, b.y1))
    });
    let bar = tree(&mut visual);
    let b = bar
        .find_by_role_and_label(Role::ScrollBar, "Vertical scroll bar")
        .and_then(|n| n.bounds())
        .expect("bar bounds");
    let scale = f64::from(visual.update(|window, _| window.scale_factor()));
    let x = px((((b.x0 + b.x1) / 2.0) / scale) as f32);
    let top = (b.y0 / scale) as f32;

    let viewport = handle.bounds().size.height.as_f32();
    let max = handle.max_offset().y.as_f32();
    assert!(max > 0.0, "content must overflow");
    let thumb = (track * viewport / (viewport + max)).max(24.0_f32.min(track)).min(track);
    let delta = 10.0_f32;
    let expected = delta * max / (track - thumb);

    // The Always bar fades in on the wall clock (FrameClock uses Instant); the thumb is only built once it is visible.
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(30));
        settle(&mut visual);
    }
    // gpui hit-tests a press against the last known pointer position, so hover the thumb first.
    visual.simulate_mouse_move(point(x, px(top + 2.0)), None, Default::default());
    settle(&mut visual);
    visual.simulate_mouse_down(point(x, px(top + 2.0)), MouseButton::Left, Default::default());
    // gpui starts the drag on the first move past its 2px threshold and stops that
    // event there, so `on_drag_move` only sees the moves after it (as in a real drag).
    visual.simulate_mouse_move(point(x, px(top + 5.0)), MouseButton::Left, Default::default());
    settle(&mut visual);
    visual.simulate_mouse_move(point(x, px(top + 2.0 + delta)), MouseButton::Left, Default::default());
    settle(&mut visual);
    let got = -handle.offset().y.as_f32();
    visual.simulate_mouse_up(point(x, px(top + 2.0 + delta)), MouseButton::Left, Default::default());
    assert!((got - expected).abs() < 1.0, "offset {got}, expected {expected}");
}

/// A lone `Scrollbar` builds on the same handle; keep the type in use so the export stays covered.
#[allow(dead_code)]
fn _lone(handle: &ScrollHandle) -> Scrollbar {
    Scrollbar::new("lone", handle)
}

// ---------------------------------------------------------------- long press on the Delay block

struct PressHost {
    fired: Rc<Cell<u32>>,
}

impl Render for PressHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let fired = self.fired.clone();
        div().size(px(200.0)).child(
            LongPress::new("press")
                .duration(Duration::from_millis(500))
                .on_long_press(move |_, _, _| fired.set(fired.get() + 1))
                .child(div().size(px(100.0))),
        )
    }
}

#[test]
fn long_press_fires_after_the_delay_and_not_before() {
    let mut app = TestAppContext::single();
    let fired = Rc::new(Cell::new(0));
    let f = fired.clone();
    let (_, mut visual) = app.add_window_view(move |_, _| PressHost { fired: f });
    settle(&mut visual);
    let at = point(px(10.0), px(10.0));
    visual.simulate_mouse_down(at, MouseButton::Left, Default::default());
    visual.executor().advance_clock(Duration::from_millis(499));
    visual.run_until_parked();
    assert_eq!(fired.get(), 0, "fired before the hold time");
    visual.executor().advance_clock(Duration::from_millis(2));
    visual.run_until_parked();
    assert_eq!(fired.get(), 1, "did not fire after the hold time");
    visual.executor().advance_clock(Duration::from_millis(2000));
    visual.run_until_parked();
    assert_eq!(fired.get(), 1, "fires once");
    visual.simulate_mouse_up(at, MouseButton::Left, Default::default());
}

#[test]
fn releasing_early_voids_the_long_press() {
    let mut app = TestAppContext::single();
    let fired = Rc::new(Cell::new(0));
    let f = fired.clone();
    let (_, mut visual) = app.add_window_view(move |_, _| PressHost { fired: f });
    settle(&mut visual);
    let at = point(px(10.0), px(10.0));
    visual.simulate_mouse_down(at, MouseButton::Left, Default::default());
    visual.executor().advance_clock(Duration::from_millis(200));
    visual.simulate_mouse_up(at, MouseButton::Left, Default::default());
    visual.executor().advance_clock(Duration::from_millis(1000));
    visual.run_until_parked();
    assert_eq!(fired.get(), 0);
}

// ---------------------------------------------------------------- OtpInput slots

struct OtpHost {
    code: Rc<RefCell<String>>,
}

impl Render for OtpHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (code, entity) = (self.code.clone(), cx.entity());
        let value = self.code.borrow().clone();
        div().w(px(400.0)).child(OtpInput::new("code", value, 4).on_change(
            move |next, _, cx| {
                *code.borrow_mut() = next;
                entity.update(cx, |_, cx| cx.notify());
            },
        ))
    }
}

#[test]
fn otp_keeps_its_node_and_takes_typing_across_slots() {
    let mut app = TestAppContext::single();
    let code = Rc::new(RefCell::new(String::new()));
    let c = code.clone();
    let (_, mut visual) = app.add_window_view(move |_, _| OtpHost { code: c });
    settle(&mut visual);
    let (at, _) = center_of(&mut visual, |t| {
        t.find_by_author_id("code")
            .and_then(|n| n.bounds())
            .map(|b| (b.x0, b.y0, b.x1, b.y1))
    });
    visual.simulate_click(at, Default::default());
    settle(&mut visual);
    assert_eq!(tree(&mut visual).focused_node().and_then(|n| n.author_id()), Some("code"));
    visual.simulate_keystrokes("1 2 3");
    settle(&mut visual);
    assert_eq!(*code.borrow(), "123", "each key fills the next slot");
    let t = tree(&mut visual);
    assert!(t.find_by_author_id("code").is_some(), "node id is stable across renders");
    assert_eq!(t.focused_node().and_then(|n| n.author_id()), Some("code"), "focus stays");
    visual.simulate_keystrokes("backspace");
    settle(&mut visual);
    assert_eq!(*code.borrow(), "12");
}

// ---------------------------------------------------------------- TabBar "more" keyed state

struct TabsHost;

impl Render for TabsHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(600.0)).h(px(300.0)).child(
            TabBar::new("bar")
                .tab(Tab::new("a", Msg::literal("Alpha")))
                .tab(Tab::new("b", Msg::literal("Beta")))
                .tab(Tab::new("c", Msg::literal("Gamma")))
                .tab(Tab::new("d", Msg::literal("Delta")))
                .max_visible(2),
        )
    }
}

#[test]
fn tab_more_menu_stays_open_across_renders() {
    let mut app = TestAppContext::single();
    let (_, mut visual) = app.add_window_view(|_, _| TabsHost);
    settle(&mut visual);
    let (at, _) = center_of(&mut visual, |t| {
        t.find_by_role_and_label(Role::Button, "More tabs")
            .and_then(|n| n.bounds())
            .map(|b| (b.x0, b.y0, b.x1, b.y1))
    });
    assert!(tree(&mut visual).find_by_label("Delta").is_none(), "hidden tab is not listed yet");
    visual.simulate_click(at, Default::default());
    settle(&mut visual);
    assert!(tree(&mut visual).find_by_label("Delta").is_some(), "More menu lists the hidden tab");
    // Re-render the host twice: the keyed Popovers entity survives, the menu stays open.
    for _ in 0..2 {
        visual.update(|window, _| window.refresh());
        settle(&mut visual);
        assert!(tree(&mut visual).find_by_label("Delta").is_some(), "menu closed after a re-render");
    }
}
