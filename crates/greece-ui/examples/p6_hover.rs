//! Hover cost probe (phase 6, T3): 100 real Buttons in one view, hover one,
//! count re-renders of the owning view and time the frames until idle.
//! The Host is a cached view inside the window root, as a screen in an app is,
//! so a frame that does not need it reuses it.
//! Run: `/tmp/greece-cargo run -p greece-ui --example p6_hover -j 2`.
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{Context, Entity, Modifiers, StyleRefinement, TestAppContext, Window, div, point, px};
use greece_ui::blocks::prelude::*;
use greece_ui::{Button, Theme, ThemeContextExt};

struct Host {
    renders: Rc<Cell<u32>>,
    render_us: Rc<Cell<f64>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let t = Instant::now();
        // Buttons keep their own height, as in a toolbar (a stretched line would
        // make every button as tall as the window).
        let mut row = div().flex().flex_wrap().content_start().items_start().size_full();
        for i in 0..100usize {
            let b = Button::new(("b", i), "Go");
            row = row.child(if std::env::var("STILL").is_ok() { b.still() } else { b });
        }
        self.render_us.set(self.render_us.get() + t.elapsed().as_secs_f64() * 1e6);
        row
    }
}

struct Root {
    host: Entity<Host>,
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.host.clone().cached(StyleRefinement::default().size_full()))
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
    let ru = Rc::new(Cell::new(0.0));
    let ru2 = ru.clone();
    let (_view, mut cx) = app.add_window_view(move |_, cx| Root {
        host: cx.new(|_| Host { renders: r, render_us: ru2 }),
    });
    pump(&mut cx);
    cx.simulate_mouse_move(point(px(900.0), px(700.0)), None, Modifiers::default());
    pump(&mut cx);
    let before = renders.get();
    ru.set(0.0);
    cx.simulate_mouse_move(point(px(10.0), px(10.0)), None, Modifiers::default());
    let (frames_in, us_in) = pump(&mut cx);
    cx.simulate_mouse_move(point(px(900.0), px(700.0)), None, Modifiers::default());
    let (frames_out, us_out) = pump(&mut cx);
    println!("per frame: in {:.0} us, out {:.0} us", us_in / frames_in.max(1) as f64, us_out / frames_out.max(1) as f64);
    println!(
        "hover in+out: view renders={} frames={} total_us={:.0} (view render fn {:.0})",
        renders.get() - before,
        frames_in + frames_out,
        us_in + us_out,
        ru.get()
    );
}
