//! A width that follows its target through the theme's Layout motion (design 6.9).
//!
//! Used by `NavBar` (collapse) and `SidePanel` (programmatic width). It keeps one
//! [`Smooth`] per id in keyed state. With reduced motion, a theme with motion off
//! or no Layout motion, it returns `None` and the caller draws the static width.

use std::time::Instant;

use gpui::{App, ElementId, Window};

use crate::blocks::motion::Transitions;
use crate::blocks::{Scope, Slot};
use crate::motion::{MotionSettings, Smooth, Sprung};
use crate::theme::{Intent, Motion, ThemeContextExt as _};

/// Longest step fed to the spring, so a stalled frame cannot jump.
const MAX_STEP: f32 = 0.05;
/// Step used for the first moving frame.
const FIRST_STEP: f32 = 1.0 / 60.0;

struct WidthState {
    smooth: Smooth,
    last: Option<Instant>,
}

/// The value in pixels (a width or an offset, told apart by `name`) to draw this frame while it moves, or `None` when it rests
/// or must not animate. `snap` lands on `target` at once (a drag the user is making).
/// Call in render only.
pub(super) fn width(
    id: &ElementId,
    name: &'static str,
    target: f32,
    snap: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<f32> {
    // gpui's clock: the virtual one in tests, so `advance_clock` moves the spring.
    let now = cx.background_executor().now();
    let theme = cx.theme().motion.clone();
    let settings = MotionSettings::from_app(cx);
    let mut transitions = Transitions::none();
    transitions.set(Intent::Layout, theme.get(Intent::Layout));
    let motion = transitions.resolve(Intent::Layout, &theme, &settings);
    let state = Scope::new(id).slot(Slot::Part(name), window, cx, |_, _| WidthState {
        smooth: Smooth::width(target),
        last: None,
    });
    state.update(cx, |s, _| {
        if snap || motion.is_none() {
            s.smooth.spring.set_target(target);
            s.smooth.spring.snap_to_target();
        } else {
            if let Some(Motion::Spring(spec)) = motion {
                s.smooth.spring = Sprung::with_config(
                    s.smooth.spring.value,
                    s.smooth.spring.target,
                    spec.stiffness,
                    spec.damping,
                    s.smooth.spring.threshold,
                );
            }
            s.smooth.spring.set_target(target);
        }
        if s.smooth.resting() {
            s.last = None;
            return None;
        }
        let dt = s.last.map_or(FIRST_STEP, |t| (now - t).as_secs_f32().min(MAX_STEP));
        s.last = Some(now);
        let value = s.smooth.follow_in(window, dt).max(0.0);
        (!s.smooth.resting()).then_some(value)
    })
}
