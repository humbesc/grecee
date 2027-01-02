//! Motion block `animator`: one keyed entity per component that owns one
//! clock and one [`Channel`] per intent in use (design 6.4).

use std::time::Instant;

use gpui::{App, Entity, Window};

use super::Transitions;
use crate::blocks::state::{Scope, Slot};
use crate::motion::{Channel, FrameClock, MotionSettings};
use crate::theme::{Intent, ThemeContextExt};

const INTENTS: [Intent; 8] = [
    Intent::Hover,
    Intent::Press,
    Intent::State,
    Intent::Enter,
    Intent::Exit,
    Intent::Layout,
    Intent::Content,
    Intent::Ambient,
];

/// One 60 Hz frame, in seconds.
const START_STEP: f32 = 1.0 / 60.0;

fn index(intent: Intent) -> usize {
    INTENTS.iter().position(|i| *i == intent).unwrap_or(0)
}

/// Keyed per component (`Slot::Motion`).
pub struct Animator {
    clock: FrameClock,
    channels: [Option<Channel>; 8],
}

impl Animator {
    fn new() -> Self {
        Self { clock: FrameClock::new(), channels: [None; 8] }
    }

    /// The animator of `scope`, or `None` when the component must take the static
    /// path: no transitions, theme off, reduced motion, or every intent off.
    /// Asked every render, so a settings flip takes effect on the next frame.
    /// `rest` gives the value an intent starts at when its channel is created
    /// (the current hover state, so switching reduced motion off does not fade in from zero).
    /// Call in render only.
    pub fn get(
        scope: &Scope,
        transitions: &Transitions,
        rest: impl Fn(Intent) -> f32,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Entity<Animator>> {
        if transitions.is_empty() {
            return None;
        }
        let settings = MotionSettings::from_app(cx);
        let theme = &cx.theme().motion;
        // One pass, no allocation: resting controls pay this on every render.
        if !transitions.iter().any(|t| transitions.resolve(t.intent, theme, &settings).is_some()) {
            return None;
        }
        let entity = scope.slot(Slot::Motion, window, cx, |_, _| Animator::new());
        let theme = cx.theme().motion.clone();
        entity.update(cx, |a, _| {
            for t in transitions.iter() {
                let Some(motion) = transitions.resolve(t.intent, &theme, &settings) else { continue };
                let slot = &mut a.channels[index(t.intent)];
                match slot {
                    Some(ch) if ch.motion() == motion => {}
                    Some(ch) => {
                        let clamp = !t.props.iter().any(|p| p.may_overshoot());
                        let mut next = Channel::new(motion, ch.value(), clamp);
                        next.set_target(ch.target());
                        *ch = next;
                    }
                    None => {
                        let clamp = !t.props.iter().any(|p| p.may_overshoot());
                        *slot = Some(Channel::new(motion, rest(t.intent), clamp));
                    }
                }
            }
        });
        Some(entity)
    }

    /// Sets the target only. Reach it with `entity.update(cx, |a, _| a.set(..))`.
    pub fn set(&mut self, intent: Intent, target: f32) {
        if let Some(ch) = &mut self.channels[index(intent)] {
            ch.set_target(target);
        }
    }

    /// Advances every channel by the time since the last frame and asks for the next
    /// frame while one still moves. Returns whether anything moves. Call in render.
    pub fn tick(&mut self, window: &mut Window, cx: &App) -> bool {
        let settings = MotionSettings::from_app(cx);
        // A fade that starts from rest takes one nominal frame now, so its first
        // frame already moves (a zero step would cost a whole frame for nothing).
        let dt = self.clock.tick(Instant::now());
        let dt = if dt > 0.0 { dt } else { START_STEP };
        let mut moving = false;
        for ch in self.channels.iter_mut().flatten() {
            ch.advance(dt, &settings);
            moving |= !ch.resting();
        }
        if moving {
            window.request_animation_frame();
        } else {
            // A long rest must not count as one huge step at the next start.
            self.clock = FrameClock::new();
        }
        moving
    }

    /// Whether `intent` has a channel, that is, it resolved to a real motion.
    pub fn drives(&self, intent: Intent) -> bool {
        self.channels[index(intent)].is_some()
    }

    /// Current value of an intent, `0.0` when it has no channel.
    pub fn amount(&self, intent: Intent) -> f32 {
        self.channels[index(intent)].as_ref().map_or(0.0, Channel::value)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, IntoElement, Render, TestAppContext, div};

    use super::*;
    use crate::motion::set_reduce_motion;
    use crate::theme::{MotionTheme, Theme};

    struct Probe {
        transitions: Transitions,
        present: bool,
        hover_rest: f32,
    }

    impl Render for Probe {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let scope = Scope::new(&"probe".into());
            let rest = self.hover_rest;
            self.present = Animator::get(&scope, &self.transitions, move |_| rest, window, cx).is_some();
            div()
        }
    }

    fn window(cx: &mut TestAppContext, theme: Theme, transitions: Transitions) -> (gpui::Entity<Probe>, gpui::VisualTestContext) {
        cx.update(|cx| cx.set_theme(theme));
        cx.add_window_view(|_, _| Probe { transitions, present: false, hover_rest: 0.0 })
    }

    fn present(view: &gpui::Entity<Probe>, vcx: &mut gpui::VisualTestContext) -> bool {
        // A test window only draws on request; force the frame so render runs.
        vcx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        vcx.run_until_parked();
        view.read_with(vcx, |p, _| p.present)
    }

    #[test]
    fn none_gives_no_animator() {
        let mut cx = TestAppContext::single();
        let (view, mut vcx) = window(&mut cx, Theme::light(), Transitions::none());
        assert!(!present(&view, &mut vcx));
    }

    #[test]
    fn reduced_motion_gives_none_and_flipping_back_restores_it() {
        let mut cx = TestAppContext::single();
        let (view, mut vcx) = window(&mut cx, Theme::light(), Transitions::pressable());
        assert!(present(&view, &mut vcx));
        vcx.update(|_, cx| set_reduce_motion(cx, true));
        assert!(!present(&view, &mut vcx), "m5: reduce flipped on");
        vcx.update(|_, cx| set_reduce_motion(cx, false));
        view.update(&mut vcx, |p, _| p.hover_rest = 1.0);
        assert!(present(&view, &mut vcx), "m5: flipped back");
    }

    #[test]
    fn theme_off_gives_no_animator() {
        let mut theme = Theme::light();
        theme.motion = MotionTheme::off();
        let mut cx = TestAppContext::single();
        let (view, mut vcx) = window(&mut cx, theme, Transitions::pressable());
        assert!(!present(&view, &mut vcx));
    }
}
