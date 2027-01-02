//! Switch, Checkbox, Radio and Card on the level motion defaults (design 6.5, phase 6 T3b).
//!
//! Reduced motion makes each instant (no animator, so the state lands at once), and the
//! switch thumb follows `checked` through the State channel of the shared animator.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{App, Context, RenderOnce, Render, TestAppContext, VisualTestContext, Window, div, px};
use greece_ui::blocks::prelude::*;
use greece_ui::motion::set_reduce_motion;
use greece_ui::theme::Intent;
use greece_ui::{Card, Checkbox, Msg, Radio, Switch};

/// State amounts seen by the last render, by id (`None`: no animator).
type Seen = Rc<RefCell<HashMap<&'static str, Option<f32>>>>;

struct Host {
    on: bool,
    seen: Seen,
}

/// Reads an animator key while rendering, at the element depth the controls render at.
#[derive(IntoElement)]
struct Probe {
    id: &'static str,
    seen: Seen,
}

impl RenderOnce for Probe {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scope = Scope::new(&self.id.into());
        let animator = Animator::get(&scope, &Transitions::chosen(), |_| 0.0, window, cx);
        let amount = animator.map(|a| a.read(cx).amount(Intent::State));
        self.seen.borrow_mut().insert(self.id, amount);
        div()
    }
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let seen = self.seen.clone();
        div()
            .size(px(300.0))
            .children(["sw", "cb", "rd", "card"].map(|id| Probe { id, seen: seen.clone() }))
            .child(Switch::new("sw", self.on).label(Msg::literal("Switch")))
            .child(Switch::new("sw-on", true).label(Msg::literal("On")))
            .child(Checkbox::new("cb", self.on).label(Msg::literal("Check")))
            .child(Radio::new("rd", self.on).label(Msg::literal("Radio")))
            .child(
                Card::new("card")
                    .title(Msg::literal("Card"))
                    .tile(px(80.0))
                    .on_click(|_, _, _| {}),
            )
    }
}

fn frame(view: &gpui::Entity<Host>, vcx: &mut VisualTestContext) {
    vcx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    vcx.run_until_parked();
    let _ = view;
}

/// The State amount of the animator keyed under `id` at the last frame, `None` when it has none.
fn state_of(seen: &Seen, id: &'static str) -> Option<f32> {
    seen.borrow().get(id).copied().flatten()
}

#[test]
fn reduced_motion_makes_each_instant() {
    let mut app = TestAppContext::single();
    let seen = Seen::default();
    let (view, mut vcx) = app.add_window_view(|_, _| Host { on: false, seen: seen.clone() });
    vcx.update(|_, cx| set_reduce_motion(cx, true));
    frame(&view, &mut vcx);
    view.update(&mut vcx, |h, cx| {
        h.on = true;
        cx.notify();
    });
    frame(&view, &mut vcx);
    for id in ["sw", "cb", "rd", "card"] {
        assert!(state_of(&seen, id).is_none(), "{id}: no animator under reduced motion");
    }
}

/// Where the thumb of `sw` sits between the off edge (`off_x`) and the thumb of the
/// always-on `sw-on` switch: `0.0` off, `1.0` on.
fn thumb_at(vcx: &mut VisualTestContext, off_x: f32) -> f32 {
    let mut x = |sel| vcx.debug_bounds(sel).expect("thumb laid out").origin.x.as_f32();
    let on_x = x("sw-on-thumb");
    (x("sw-thumb") - off_x) / (on_x - off_x)
}

#[test]
fn switch_thumb_follows_checked() {
    let mut app = TestAppContext::single();
    let seen = Seen::default();
    let (view, mut vcx) = app.add_window_view(|_, _| Host { on: false, seen: seen.clone() });
    vcx.update(|_, cx| set_reduce_motion(cx, false));
    frame(&view, &mut vcx);
    let off_x = vcx.debug_bounds("sw-thumb").expect("thumb laid out").origin.x.as_f32();
    assert!(off_x < vcx.debug_bounds("sw-on-thumb").unwrap().origin.x.as_f32());
    let mut settle = |on: bool, vcx: &mut VisualTestContext| {
        view.update(vcx, |h, cx| {
            h.on = on;
            cx.notify();
        });
        let mut path = Vec::new();
        for _ in 0..200 {
            frame(&view, vcx);
            std::thread::sleep(Duration::from_millis(16));
            let at = thumb_at(vcx, off_x);
            path.push(at);
            if (at - f32::from(u8::from(on))).abs() < 0.01 {
                break;
            }
        }
        path
    };
    let up = settle(true, &mut vcx);
    let on = *up.last().unwrap();
    assert!((on - 1.0).abs() < 0.05, "thumb settles at the on edge, got {on}");
    assert!(up.iter().any(|&v| v > 0.05 && v < 0.95), "thumb moves through between: {up:?}");
    let down = settle(false, &mut vcx);
    let off = *down.last().unwrap();
    assert!(off.abs() < 0.05, "thumb returns to the off edge, got {off}");
}
