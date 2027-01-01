//! Switch, Checkbox, Radio and Card on the level motion defaults (design 6.5, phase 6 T3b).
//!
//! Reduced motion makes each instant (no animator, so the state lands at once), and the
//! switch thumb follows `checked` through the State channel of the shared animator.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{Context, Render, TestAppContext, VisualTestContext, Window, div, px};
use greece_ui::blocks::prelude::*;
use greece_ui::motion::set_reduce_motion;
use greece_ui::theme::Intent;
use greece_ui::{Card, Checkbox, Msg, Radio, Switch};

struct Host {
    on: bool,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(300.0))
            .child(Switch::new("sw", self.on).label(Msg::literal("Switch")))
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

/// The State amount of the animator keyed under `id`, `None` when it has none.
fn state_of(id: &'static str, vcx: &mut VisualTestContext) -> Option<f32> {
    vcx.update(|window, cx| {
        let scope = Scope::new(&id.into());
        let animator = Animator::get(&scope, &Transitions::chosen(), |_| 0.0, window, cx);
        animator.map(|a| a.read(cx).amount(Intent::State))
    })
}

#[test]
fn reduced_motion_makes_each_instant() {
    let mut app = TestAppContext::single();
    let (view, mut vcx) = app.add_window_view(|_, _| Host { on: false });
    vcx.update(|_, cx| set_reduce_motion(cx, true));
    frame(&view, &mut vcx);
    view.update(&mut vcx, |h, _| h.on = true);
    frame(&view, &mut vcx);
    for id in ["sw", "cb", "rd", "card"] {
        assert!(state_of(id, &mut vcx).is_none(), "{id}: no animator under reduced motion");
    }
}

#[test]
fn switch_thumb_follows_checked() {
    let mut app = TestAppContext::single();
    let (view, mut vcx) = app.add_window_view(|_, _| Host { on: false });
    vcx.update(|_, cx| set_reduce_motion(cx, false));
    frame(&view, &mut vcx);
    assert_eq!(state_of("sw", &mut vcx), Some(0.0), "off at rest: thumb at the off edge");
    view.update(&mut vcx, |h, _| h.on = true);
    for _ in 0..200 {
        frame(&view, &mut vcx);
        std::thread::sleep(Duration::from_millis(16));
        if state_of("sw", &mut vcx).is_some_and(|v| v > 0.99) {
            break;
        }
    }
    let on = state_of("sw", &mut vcx).unwrap();
    assert!((on - 1.0).abs() < 0.05, "thumb settles at the on edge, got {on}");
    view.update(&mut vcx, |h, _| h.on = false);
    for _ in 0..200 {
        frame(&view, &mut vcx);
        std::thread::sleep(Duration::from_millis(16));
        if state_of("sw", &mut vcx).is_some_and(|v| v < 0.01) {
            break;
        }
    }
    let off = state_of("sw", &mut vcx).unwrap();
    assert!(off.abs() < 0.05, "thumb returns to the off edge, got {off}");
}
