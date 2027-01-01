//! Hover cost probe (phase 6, T3): 100 real Buttons in one view, hover one,
//! count re-renders of the owning view and time the frames until idle.
//! Run: `/tmp/greece-cargo run -p greece-ui --example p6_hover -j 2`.
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{Context, Modifiers, TestAppContext, Window, div, point, px};
use greece_ui::{Button, Theme, ThemeContextExt};

struct Host {
    renders: Rc<Cell<u32>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let mut row = div().flex().flex_wrap().size_full();
        for i in 0..100usize {
            row = row.child(Button::new(("b", i), "Go"));
        }
        row
    }
}

fn pump(cx: &mut gpui::VisualTestContext) -> (u32, f64) {
    let (mut frames, mut us) = (0, 0.0);
    for _ in 0..120 {
        let t = Instant::now();
        let ran = cx.run_frame();
        cx.run_until_parked();
        if !ran {
            break;
        }
        frames += 1;
        us += t.elapsed().as_secs_f64() * 1e6;
    }
    (frames, us)
}

fn main() {
    let mut app = TestAppContext::single();
    app.update(|cx| cx.set_theme(Theme::light()));
    let renders = Rc::new(Cell::new(0));
    let r = renders.clone();
    let (_view, mut cx) = app.add_window_view(move |_, _| Host { renders: r });
    pump(&mut cx);
    cx.simulate_mouse_move(point(px(900.0), px(700.0)), None, Modifiers::default());
    pump(&mut cx);
    let before = renders.get();
    cx.simulate_mouse_move(point(px(10.0), px(10.0)), None, Modifiers::default());
    let (frames_in, us_in) = pump(&mut cx);
    cx.simulate_mouse_move(point(px(900.0), px(700.0)), None, Modifiers::default());
    let (frames_out, us_out) = pump(&mut cx);
    println!(
        "hover in+out: view renders={} frames={} total_us={:.0}",
        renders.get() - before,
        frames_in + frames_out,
        us_in + us_out
    );
}
