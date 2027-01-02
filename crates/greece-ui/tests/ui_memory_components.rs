//! Scroll offset and tab choice persist through `UiMemory` (design 8.5, 8.6).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    Context, ElementId, InteractiveElement as _, IntoElement, ParentElement, Render, ScrollHandle,
    Styled, TestAppContext, TestBackgroundExecutorExt as _, VisualTestContext, Window, div, px,
};
use greece_ui::ui_memory::{FakeMemory, UiKey, recall, remember};
use greece_ui::{AppearanceSettings, Msg, ScrollArea, Tab, Tabs, ThemeContextExt as _};

/// Draws frames for three seconds of clock, so a panel swap (Tabs, a gentle spring stepped
/// at most 0.1 s a frame) comes to rest and only the chosen panel is built: while it runs
/// both are built and `shown` would hold the old one.
fn settle(visual: &mut VisualTestContext) {
    for _ in 0..30 {
        visual.executor().advance_clock(std::time::Duration::from_millis(100));
        visual.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        visual.run_until_parked();
    }
}

// ---------------------------------------------------------------- scroll

struct ScrollHost {
    id: ElementId,
    content: Rc<Cell<f32>>,
    caller: Option<ScrollHandle>,
}

impl Render for ScrollHost {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut area = ScrollArea::new(self.id.clone())
            .size_full()
            .child(div().debug_selector(|| "content".into()).w_full().h(px(self.content.get())));
        if let Some(handle) = &self.caller {
            area = area.handle(handle);
        }
        div().w(px(300.0)).h(px(200.0)).child(area)
    }
}

fn key() -> UiKey {
    UiKey::scoped("scroll", "log")
}

/// A window with the area, memory installed and `saved` stored before the first frame.
fn scroll_view(
    cx: &mut TestAppContext,
    id: impl Into<ElementId>,
    content: f32,
    saved: Option<[f32; 2]>,
    caller: Option<ScrollHandle>,
) -> (Rc<FakeMemory>, Rc<Cell<f32>>, VisualTestContext) {
    let memory = FakeMemory::new();
    cx.update(|cx| {
        memory.install(cx);
        if let Some(saved) = saved {
            remember(&key(), &saved, cx);
        }
    });
    let content = Rc::new(Cell::new(content));
    let (host, id) = (content.clone(), id.into());
    let (_, mut visual) =
        cx.add_window_view(move |_, _| ScrollHost { id, content: host, caller });
    settle(&mut visual);
    (memory, content, visual)
}

/// How far the content has moved up, from where the debug selector drew it. The viewport
/// keeps a clear focus-ring border, so the content rests that far inside the window edge.
fn scrolled(visual: &mut VisualTestContext) -> f32 {
    let ring = visual.update(|_, cx| cx.theme().metrics.focus_ring_width);
    ring - visual.debug_bounds("content").expect("content drawn").origin.y.as_f32()
}

fn saved(cx: &mut TestAppContext) -> Option<[f32; 2]> {
    cx.update(|cx| recall::<[f32; 2]>(&key(), cx))
}

#[test]
fn scroll_recall_is_applied() {
    let mut cx = TestAppContext::single();
    let (_m, _c, mut visual) = scroll_view(&mut cx, "log", 1000.0, Some([0.0, 300.0]), None);
    assert_eq!(scrolled(&mut visual), 300.0);
}

#[test]
fn a_clamp_or_late_content_never_writes_and_the_offset_returns() {
    let mut cx = TestAppContext::single();
    // Content is shorter than the saved offset: the area waits and keeps the saved value.
    let (_m, content, mut visual) = scroll_view(&mut cx, "log", 100.0, Some([0.0, 300.0]), None);
    assert_eq!(scrolled(&mut visual), 0.0);
    assert_eq!(saved(&mut cx), Some([0.0, 300.0]), "a clamp to 0 must not write");
    // The content arrives: the saved offset is applied, still unwritten.
    content.set(1000.0);
    settle(&mut visual);
    assert_eq!(scrolled(&mut visual), 300.0);
    assert_eq!(saved(&mut cx), Some([0.0, 300.0]));
}

#[test]
fn a_user_scroll_is_saved() {
    let mut cx = TestAppContext::single();
    let (_m, _c, mut visual) = scroll_view(&mut cx, "log", 1000.0, None, None);
    visual.update(|window, cx| window.focus_next(cx));
    visual.simulate_keystrokes("end");
    settle(&mut visual);
    let moved = scrolled(&mut visual);
    assert!(moved > 0.0, "the key moved the area");
    assert_eq!(saved(&mut cx), Some([0.0, moved]));
}

#[test]
fn a_caller_handle_wins_and_nothing_is_saved() {
    let mut cx = TestAppContext::single();
    let handle = ScrollHandle::new();
    let (_m, _c, mut visual) =
        scroll_view(&mut cx, "log", 1000.0, Some([0.0, 300.0]), Some(handle.clone()));
    assert_eq!(scrolled(&mut visual), 0.0, "the saved offset is not applied");
    visual.update(|window, cx| window.focus_next(cx));
    visual.simulate_keystrokes("end");
    settle(&mut visual);
    assert!(scrolled(&mut visual) > 0.0);
    assert_eq!(saved(&mut cx), Some([0.0, 300.0]), "nothing written");
}

#[test]
fn scroll_no_fixed_name_no_save() {
    let mut cx = TestAppContext::single();
    let (memory, _c, mut visual) = scroll_view(&mut cx, 7_usize, 1000.0, None, None);
    visual.update(|window, cx| window.focus_next(cx));
    visual.simulate_keystrokes("end");
    settle(&mut visual);
    assert!(scrolled(&mut visual) > 0.0);
    assert!(memory.is_empty());
}

#[test]
fn a_wrong_shape_scroll_value_is_ignored() {
    let mut cx = TestAppContext::single();
    for bad in [
        serde_json::json!("far"),
        serde_json::json!([-5.0, 10.0]),
        serde_json::json!([1.0]),
    ] {
        let memory = FakeMemory::new();
        cx.update(|cx| {
            use greece_ui::ui_memory::UiMemory as _;
            memory.install(cx);
            memory.remember(&key(), bad, cx);
        });
        let content = Rc::new(Cell::new(1000.0));
        let host = content.clone();
        let (_, mut visual) = cx.add_window_view(move |_, _| ScrollHost {
            id: "log".into(),
            content: host,
            caller: None,
        });
        settle(&mut visual);
        assert_eq!(scrolled(&mut visual), 0.0);
    }
}

// ------------------------------------------------------------------ tabs

struct TabsHost {
    id: ElementId,
    count: Rc<Cell<usize>>,
    shown: Rc<RefCell<String>>,
    selected: Option<usize>,
}

impl Render for TabsHost {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown.clone();
        let mut tabs = Tabs::new(self.id.clone()).content(move |key, _, _| {
            *shown.borrow_mut() = key.to_string();
            div().into_any_element()
        });
        for i in 0..self.count.get() {
            tabs = tabs.tab(Tab::new(format!("t{i}"), Msg::literal("Tab")));
        }
        if let Some(i) = self.selected {
            tabs = tabs.selected(i);
        }
        tabs
    }
}

type TabsView = (Rc<FakeMemory>, Rc<Cell<usize>>, Rc<RefCell<String>>, VisualTestContext);

fn tab_key() -> UiKey {
    UiKey::scoped("tab", "view")
}

fn tabs_view(
    cx: &mut TestAppContext,
    id: impl Into<ElementId>,
    count: usize,
    saved: Option<serde_json::Value>,
    selected: Option<usize>,
) -> TabsView {
    let memory = FakeMemory::new();
    cx.update(|cx| {
        use greece_ui::ui_memory::UiMemory as _;
        memory.install(cx);
        if let Some(saved) = saved {
            memory.remember(&tab_key(), saved, cx);
        }
    });
    let (count, shown) = (Rc::new(Cell::new(count)), Rc::new(RefCell::new(String::new())));
    let (c, s, id) = (count.clone(), shown.clone(), id.into());
    let (_, mut visual) = cx.add_window_view(move |_, _| TabsHost {
        id,
        count: c,
        shown: s,
        selected,
    });
    settle(&mut visual);
    (memory, count, shown, visual)
}

fn saved_tab(cx: &mut TestAppContext) -> Option<usize> {
    cx.update(|cx| recall::<usize>(&tab_key(), cx))
}

#[test]
fn tab_recall_is_applied() {
    let mut cx = TestAppContext::single();
    let (_m, _c, shown, _v) = tabs_view(&mut cx, "view", 3, Some(2.into()), None);
    assert_eq!(&*shown.borrow(), "t2");
}

#[test]
fn a_tab_past_the_end_shows_the_last_is_not_written_and_returns_when_tabs_arrive() {
    let mut cx = TestAppContext::single();
    let (_m, count, shown, mut visual) = tabs_view(&mut cx, "view", 2, Some(3.into()), None);
    assert_eq!(&*shown.borrow(), "t1");
    assert_eq!(saved_tab(&mut cx), Some(3), "a clamp must not write");
    count.set(5);
    settle(&mut visual);
    assert_eq!(&*shown.borrow(), "t3");
    assert_eq!(saved_tab(&mut cx), Some(3));
}

#[test]
fn a_user_choice_is_saved() {
    let mut cx = TestAppContext::single();
    let (_m, _c, shown, mut visual) = tabs_view(&mut cx, "view", 3, None, None);
    visual.update(|window, cx| window.focus_next(cx));
    settle(&mut visual);
    visual.simulate_keystrokes("right");
    settle(&mut visual);
    assert_eq!(&*shown.borrow(), "t1");
    assert_eq!(saved_tab(&mut cx), Some(1));
}

#[test]
fn a_caller_value_wins_and_nothing_is_saved() {
    let mut cx = TestAppContext::single();
    let (_m, _c, shown, mut visual) = tabs_view(&mut cx, "view", 3, Some(2.into()), Some(0));
    assert_eq!(&*shown.borrow(), "t0");
    visual.update(|window, cx| window.focus_next(cx));
    visual.simulate_keystrokes("right");
    settle(&mut visual);
    assert_eq!(saved_tab(&mut cx), Some(2), "nothing written");
}

#[test]
fn tabs_no_fixed_name_no_save() {
    let mut cx = TestAppContext::single();
    let (memory, _c, shown, mut visual) = tabs_view(&mut cx, 9_usize, 3, None, None);
    visual.update(|window, cx| window.focus_next(cx));
    settle(&mut visual);
    visual.simulate_keystrokes("right");
    settle(&mut visual);
    assert_eq!(&*shown.borrow(), "t1", "the strip still holds the choice");
    assert!(memory.is_empty());
}

#[test]
fn a_wrong_shape_tab_value_is_ignored() {
    let mut cx = TestAppContext::single();
    for bad in [serde_json::json!("two"), serde_json::json!(-1), serde_json::json!(1.5)] {
        let (_m, _c, shown, _v) = tabs_view(&mut cx, "view", 3, Some(bad), None);
        assert_eq!(&*shown.borrow(), "t0");
    }
}

// ------------------------------------------------------------ appearance

#[test]
fn appearance_round_trips_through_json_and_globals() {
    let cx = TestAppContext::single();
    let want = AppearanceSettings {
        theme: greece_ui::ThemeChoice::Dark,
        scale: 1.25,
        blur: false,
        reduce_motion: true,
        ..Default::default()
    };
    let json = serde_json::to_value(want).unwrap();
    let back: AppearanceSettings = serde_json::from_value(json).unwrap();
    assert_eq!(back, want);
    let got = cx.update(|cx| {
        back.apply(cx);
        AppearanceSettings::from_globals(cx)
    });
    assert_eq!(got, Some(want));
    // A custom palette is not one of the choices.
    let custom = cx.update(|cx| {
        let mut theme = greece_ui::Theme::dark();
        theme.accent = gpui::red();
        greece_ui::set_theme(theme, cx);
        AppearanceSettings::from_globals(cx)
    });
    assert_eq!(custom, None);
}
