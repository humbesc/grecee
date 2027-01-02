//! Motion block `content`: what changes inside a component over time, apart
//! from its own state (design 6.8). `ContentSwitch` swaps one panel for
//! another, `Rolling` counts a number to its target, `glides` says whether a
//! content move may travel at all.
//!
//! All three follow the `Content` intent of the theme. With reduced motion,
//! a theme that is off, or `Content` set to `Off`, a swap lands at once and
//! only the current panel is built.

use gpui::prelude::*;
use gpui::{AnyElement, App, ElementId, SharedString, Window, div, px};

use crate::blocks::state::{Scope, Slot};
use crate::motion::{Channel, FrameClock, MotionSettings};
use crate::theme::{Intent, Motion, MotionTheme, ThemeContextExt as _};

/// Distance a slide or rise travels, in logical pixels.
const TRAVEL: f32 = 24.0;

/// Whether content may move: the theme is on, `Content` is not `Off`, and the user did not reduce motion.
pub fn glides(theme: &MotionTheme, settings: &MotionSettings) -> bool {
    theme.enabled && !settings.reduce_motion.is_active() && theme.get(Intent::Content) != Motion::Off
}

/// How a panel leaves and the next one arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swap {
    /// Opacity only.
    Fade,
    /// Opacity and a shift along the axis (horizontal or vertical).
    Slide(gpui::Axis),
    /// Opacity and a small rise from below.
    Rise,
}

struct SwitchState {
    shown: SharedString,
    prev: Option<SharedString>,
    channel: Channel,
    clock: FrameClock,
}

/// Swaps panels by key. `build(key)` runs for the current key always, and for
/// the previous key while the `Content` channel still moves.
pub struct ContentSwitch {
    id: ElementId,
    key: SharedString,
    swap: Swap,
    direction: Option<i8>,
}

impl ContentSwitch {
    /// A switch showing the panel of `key`. `id` keys its state.
    pub fn new(id: impl Into<ElementId>, key: impl Into<SharedString>) -> Self {
        Self { id: id.into(), key: key.into(), swap: Swap::Fade, direction: None }
    }

    /// How panels swap. Default: `Fade`.
    pub fn swap(mut self, swap: Swap) -> Self {
        self.swap = swap;
        self
    }

    /// `1` when the new panel comes after the old one in order, `-1` before. Default `1`.
    pub fn direction(mut self, direction: i8) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Builds the panel, or both panels while a swap runs. Call in render only.
    pub fn render(
        self,
        build: &dyn Fn(&SharedString, &mut Window, &mut App) -> AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let settings = MotionSettings::from_app(cx);
        let theme = cx.theme().motion.clone();
        let motion = theme.get(Intent::Content);
        let on = glides(&theme, &settings);
        let (key, swap) = (self.key.clone(), self.swap);
        let state = Scope::new(&self.id).slot(Slot::Part("content"), window, cx, |_, _| SwitchState {
            shown: key.clone(),
            prev: None,
            channel: Channel::new(motion, 1.0, true),
            clock: FrameClock::new(),
        });
        // gpui's clock: the virtual one in tests, so `advance_clock` moves the swap.
        let now = cx.background_executor().now();
        let (prev, amount) = state.update(cx, |s, _| {
            if s.shown != key {
                if on {
                    s.prev = Some(std::mem::replace(&mut s.shown, key.clone()));
                    s.channel = Channel::new(motion, 0.0, true);
                    s.channel.set_target(1.0);
                    s.clock = FrameClock::new();
                } else {
                    s.shown = key.clone();
                    s.prev = None;
                }
            }
            if !on {
                s.prev = None;
            }
            if s.prev.is_some() {
                let dt = s.clock.tick(now);
                s.channel.advance(dt, &settings);
                if s.channel.resting() {
                    s.prev = None;
                }
            }
            (s.prev.clone(), s.channel.value())
        });
        let Some(prev) = prev else {
            return build(&key, window, cx);
        };
        window.request_animation_frame();
        let incoming = build(&key, window, cx);
        let outgoing = build(&prev, window, cx);
        let sign = f32::from(self.direction.unwrap_or(1).signum());
        let (out_shift, in_shift) = shifts(swap, sign, amount);
        let place = |el: gpui::Div, (dx, dy): (f32, f32)| el.left(px(dx)).top(px(dy));
        // shortcut: gpui has no aria-hidden setter, so the outgoing panel is marked disabled
        // and the blocker covers it for the short swap. Upgrade when gpui can hide a subtree
        // from the accessibility tree.
        div()
            .id(ElementId::from((self.id.clone(), "swap")))
            .relative()
            .child(place(div().relative().opacity(amount).child(incoming), in_shift))
            .child(place(
                div().absolute().top_0().left_0().size_full().opacity(1.0 - amount).child(
                    div()
                        .id(ElementId::from((self.id.clone(), "outgoing")))
                        .aria_disabled(true)
                        .size_full()
                        .child(outgoing),
                ),
                out_shift,
            ))
            .child(div().absolute().top_0().left_0().size_full().occlude())
            .into_any_element()
    }
}

/// Offsets `(dx, dy)` of the outgoing and the incoming panel at `amount` (0 to 1).
fn shifts(swap: Swap, sign: f32, amount: f32) -> ((f32, f32), (f32, f32)) {
    let d = match swap {
        Swap::Fade => return ((0.0, 0.0), (0.0, 0.0)),
        Swap::Rise => return ((0.0, 0.0), (0.0, TRAVEL * (1.0 - amount))),
        Swap::Slide(gpui::Axis::Horizontal) => (sign, 0.0),
        Swap::Slide(gpui::Axis::Vertical) => (0.0, sign),
    };
    let out = -amount * TRAVEL;
    let inn = (1.0 - amount) * TRAVEL;
    ((d.0 * out, d.1 * out), (d.0 * inn, d.1 * inn))
}

/// A number that counts to its target through the `Content` motion.
/// Caller-owned state: call [`Rolling::advance`] once per frame.
#[derive(Clone, Copy, Debug)]
pub struct Rolling {
    channel: Channel,
    from: f64,
    to: f64,
}

impl Rolling {
    /// Rests at `value`.
    pub fn new(value: f64, motion: Motion) -> Self {
        // Not clamped (D16): a counter may pass its target by a digit on a spring.
        Self { channel: Channel::new(motion, 1.0, false), from: value, to: value }
    }

    /// The number to reach. Starts from the value shown now.
    pub fn set(&mut self, target: f64) {
        if target == self.to {
            return;
        }
        self.from = self.value_f64();
        self.to = target;
        self.channel = Channel::new(self.channel.motion(), 0.0, false);
        self.channel.set_target(1.0);
    }

    /// Moves `dt` seconds forward. Returns whether it still moves.
    pub fn advance(&mut self, dt: f32, settings: &MotionSettings) -> bool {
        self.channel.advance(dt, settings);
        !self.channel.resting()
    }

    fn value_f64(&self) -> f64 {
        if self.channel.resting() {
            return self.to;
        }
        self.from + (self.to - self.from) * f64::from(self.channel.value())
    }

    /// The number to show now. Whole once the channel rests, so it ends on the target exactly.
    pub fn value(&self) -> i64 {
        self.value_f64().round() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{MotionPace, ReduceMotion};
    use crate::theme::Ease;

    const CURVE: Motion = Motion::Curve { ms: 100, ease: Ease::Linear };

    fn settings(reduce: bool) -> MotionSettings {
        MotionSettings::new(MotionPace::default(), if reduce { ReduceMotion::Reduce } else { ReduceMotion::NoPreference })
    }

    #[test]
    fn glides_follows_theme_and_reduced_motion() {
        assert!(glides(&MotionTheme::standard(), &settings(false)));
        assert!(!glides(&MotionTheme::standard(), &settings(true)));
        assert!(!glides(&MotionTheme::off(), &settings(false)));
    }

    #[test]
    fn rolling_counts_to_its_target_and_ends_exactly() {
        let mut r = Rolling::new(0.0, CURVE);
        r.set(100.0);
        assert_eq!(r.value(), 0);
        assert!(r.advance(0.05, &settings(false)));
        assert_eq!(r.value(), 50);
        assert!(!r.advance(0.2, &settings(false)));
        assert_eq!(r.value(), 100);
    }

    #[test]
    fn rolling_under_reduced_motion_lands_at_once() {
        let mut r = Rolling::new(5.0, CURVE);
        r.set(42.0);
        r.advance(0.0, &settings(true));
        assert_eq!(r.value(), 42);
    }

    #[test]
    fn slide_moves_panels_in_opposite_ways_and_fade_stays_put() {
        let (out, inn) = shifts(Swap::Slide(gpui::Axis::Horizontal), 1.0, 0.5);
        assert!(out.0 < 0.0 && inn.0 > 0.0);
        assert_eq!(shifts(Swap::Fade, 1.0, 0.5), ((0.0, 0.0), (0.0, 0.0)));
        let (_, rest) = shifts(Swap::Rise, 1.0, 1.0);
        assert_eq!(rest, (0.0, 0.0));
    }
}
