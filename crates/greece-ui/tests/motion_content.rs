//! Content and ambient motion (design 6.8, 9.9, T5): a `Loop` redraws at most once per
//! `redraw_ms`, reduced motion and a sober theme stop ambient loops, and a `ContentSwitch`
//! builds both panels during a swap and one after it. Written for the promotion gate.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Render, SharedString, TestAppContext, VisualTestContext, Window, div};
use greece_ui::blocks::ContentSwitch;
use greece_ui::motion::{ambient_phase, set_reduce_motion};
use greece_ui::theme::{LoopShape, LoopSpec, MotionTheme, Theme, ThemeContextExt as _};

const REDRAW_MS: u32 = 100;

fn spec() -> LoopSpec {
    LoopSpec { period_ms: 800, shape: LoopShape::Spin, redraw_ms: REDRAW_MS }
}

/// Renders one ambient loop and counts renders and the last phase it saw.
struct Loop {
    renders: Rc<Cell<u32>>,
    phase: Rc<Cell<Option<f32>>>,
}

impl Render for Loop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        self.phase.set(ambient_phase(window, cx, "loop".into(), spec()));
        div()
    }
}

fn draw(vcx: &mut VisualTestContext) {
    vcx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    vcx.run_until_parked();
}

#[allow(clippy::type_complexity)]
fn setup(theme: Theme, reduce: bool) -> (TestAppContext, Rc<Cell<u32>>, Rc<Cell<Option<f32>>>) {
    let app = TestAppContext::single();
    let renders = Rc::new(Cell::new(0));
    let phase = Rc::new(Cell::new(None));
    app.update(|cx| {
        cx.set_theme(theme);
        set_reduce_motion(cx, reduce);
    });
    (app, renders, phase)
}

#[test]
fn a_loop_redraws_at_most_once_per_redraw_ms() {
    let (mut app, renders, phase) = setup(Theme::light(), false);
    let (r, p) = (renders.clone(), phase.clone());
    let (_view, mut vcx) = app.add_window_view(move |_, _| Loop { renders: r, phase: p });
    draw(&mut vcx);
    let first = renders.get();
    // Half an interval: no redraw is due.
    vcx.executor().advance_clock(Duration::from_millis(u64::from(REDRAW_MS / 2)));
    vcx.run_until_parked();
    assert_eq!(renders.get(), first, "no redraw before redraw_ms");
    // Ten intervals of ticks: at most one redraw per interval.
    for _ in 0..10 {
        vcx.executor().advance_clock(Duration::from_millis(u64::from(REDRAW_MS)));
        vcx.run_until_parked();
        draw(&mut vcx);
    }
    assert!(renders.get() - first <= 11, "at most one redraw per interval, got {}", renders.get() - first);
    assert!(phase.get().is_some());
}

#[test]
fn reduced_motion_stops_the_loop() {
    let (mut app, renders, phase) = setup(Theme::light(), true);
    let (r, p) = (renders.clone(), phase.clone());
    let (_view, mut vcx) = app.add_window_view(move |_, _| Loop { renders: r, phase: p });
    draw(&mut vcx);
    let first = renders.get();
    vcx.executor().advance_clock(Duration::from_secs(5));
    vcx.run_until_parked();
    assert_eq!(renders.get(), first, "nothing is scheduled");
    assert_eq!(phase.get(), None, "the caller draws its static form");
}

#[test]
fn a_theme_without_ambient_motion_stops_the_loop() {
    let mut theme = Theme::light();
    theme.motion = MotionTheme::sober();
    let (mut app, renders, phase) = setup(theme, false);
    let (r, p) = (renders.clone(), phase.clone());
    let (_view, mut vcx) = app.add_window_view(move |_, _| Loop { renders: r, phase: p });
    draw(&mut vcx);
    assert_eq!(phase.get(), None);
}

/// Counts how many panels the builder made in the last render.
struct Tabs {
    key: SharedString,
    built: Rc<Cell<u32>>,
}

impl Render for Tabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.built.set(0);
        let built = self.built.clone();
        let build = move |key: &SharedString, _: &mut Window, _: &mut gpui::App| -> AnyElement {
            built.set(built.get() + 1);
            div().child(key.clone()).into_any_element()
        };
        ContentSwitch::new("tabs", self.key.clone()).render(&build, window, cx)
    }
}

fn swap_builds(reduce: bool) -> (u32, u32) {
    let (mut app, _, _) = setup(Theme::light(), reduce);
    let built = Rc::new(Cell::new(0));
    let b = built.clone();
    let (view, mut vcx) = app.add_window_view(move |_, _| Tabs { key: "a".into(), built: b });
    draw(&mut vcx);
    view.update(&mut vcx, |t, cx| {
        t.key = "b".into();
        cx.notify();
    });
    draw(&mut vcx);
    let during = built.get();
    // Let the channel finish (each frame needs a draw).
    for _ in 0..40 {
        // ContentSwitch reads the wall clock (`Instant`), which advance_clock does not move.
        std::thread::sleep(Duration::from_millis(50));
        vcx.update(|window, _| window.refresh());
        draw(&mut vcx);
    }
    (during, built.get())
}

#[test]
fn a_swap_builds_both_panels_and_then_one() {
    assert_eq!(swap_builds(false), (2, 1));
}

#[test]
fn a_swap_under_reduced_motion_builds_one_panel() {
    assert_eq!(swap_builds(true), (1, 1));
}

#[test]
fn the_theme_still_reads() {
    // Guards the import of the theme context in this file.
    let (app, _, _) = setup(Theme::light(), false);
    assert!(app.update(|cx| cx.theme().motion.enabled));
}
