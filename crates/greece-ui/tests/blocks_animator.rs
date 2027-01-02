//! Control hover hookup with the animator (design 9.5, T3): the control
//! renders and hovers in a debug build with transitions on, and a control with
//! the default `Transitions::none()` is unchanged. The hover handler must not
//! call `request_animation_frame` or `current_view` (spike finding 1): a
//! panic here means it did.

use gpui::prelude::*;
use gpui::{App, Context, Modifiers, Render, Role, TestAppContext, Window, div, point, px};
use greece_ui::blocks::prelude::*;
use greece_ui::motion::set_reduce_motion;
use greece_ui::theme::{Intent, Motion};
use greece_ui::{Msg, StateStyle};

#[derive(IntoElement, greece_ui::Block)]
#[block(level = Control)]
struct Probe {
    base: ControlData,
}

impl RenderOnce for Probe {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.base.wire(div().size(px(40.0)), window, cx)
    }
}

struct Host {
    on: bool,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut base = ControlData::new("anim", Role::Button);
        if self.on {
            base.frame.transitions = Transitions::pressable();
        }
        let hover = gpui::StyleRefinement::default().bg(gpui::rgb(0x336699));
        div().size(px(200.0)).child(
            Probe { base }
                .aria_label(Msg::literal("Anim"))
                .style(StateStyle::new().hover(hover))
                .transition(Intent::Hover, Motion::Off),
        )
    }
}

fn hover_cycle(on: bool, reduce: bool) {
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view(move |_, _| Host { on });
    cx.update(|_, cx| set_reduce_motion(cx, reduce));
    cx.simulate_mouse_move(point(px(150.0), px(150.0)), None, Modifiers::default());
    cx.simulate_mouse_move(point(px(10.0), px(10.0)), None, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_move(point(px(150.0), px(150.0)), None, Modifiers::default());
    cx.run_until_parked();
}

#[test]
fn hover_with_transitions_none_does_not_panic() {
    hover_cycle(false, false);
}

#[test]
fn hover_with_transitions_on_does_not_panic() {
    hover_cycle(true, false);
}

#[test]
fn hover_with_transitions_on_and_reduced_motion_does_not_panic() {
    hover_cycle(true, true);
}
