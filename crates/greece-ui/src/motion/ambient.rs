//! Ambient loops (`Motion::Loop`, design 6.8): the clock of Spinner and Skeleton.
//!
//! Responsibility: tell a looping component where it is in its cycle, whether
//! the loop runs at all, and ask for the next redraw no sooner than the loop's
//! `redraw_ms`. The loop is off when the theme is off, the theme's ambient
//! effect is off, the theme's `Ambient` intent is `Off`, or reduced motion is
//! on. Then the caller draws its static form. It owns the clock; no channel or
//! animation frame is used, so a loop never redraws every frame.

use std::time::{Duration, Instant};

use gpui::{App, ElementId, Task, Window};

use super::MotionSettings;
use crate::blocks::{Scope, Slot};
use crate::blocks::Transitions;
use crate::theme::{Intent, LoopSpec, Motion, ThemeContextExt as _};

/// Position in a loop, `0.0..1.0`, after `elapsed` with a cycle of `period`.
pub fn phase_at(elapsed: Duration, period: Duration) -> f32 {
    if period.is_zero() {
        return 0.0;
    }
    (elapsed.as_secs_f32() / period.as_secs_f32()).fract()
}

/// The shortest time between redraws: the larger of the component's and the theme's `redraw_ms`.
pub fn redraw_interval(spec: LoopSpec, theme_ambient: Motion) -> Duration {
    let theme_ms = match theme_ambient {
        Motion::Loop(t) => t.redraw_ms,
        _ => 0,
    };
    Duration::from_millis(spec.redraw_ms.max(theme_ms).max(1) as u64)
}

struct Clock {
    start: Instant,
    pending: Option<Task<()>>,
}

/// The phase of `spec` at normal pace, or `None` when the loop must not run.
/// Redraws at most once per [`redraw_interval`]. `id` keys the clock.
pub fn ambient_phase(window: &mut Window, cx: &mut App, id: ElementId, spec: LoopSpec) -> Option<f32> {
    let settings = MotionSettings::from_app(cx);
    let theme = &cx.theme().motion;
    let on = theme.enabled && theme.effects.ambient;
    let motion = Transitions::ambient(spec).resolve(Intent::Ambient, theme, &settings)?;
    if !on {
        return None;
    }
    let interval = redraw_interval(spec, theme.get(Intent::Ambient));
    let period = Duration::from_millis(spec.period_ms as u64);
    debug_assert!(matches!(motion, Motion::Loop(_)));
    let state = Scope::new(&id).slot(Slot::Motion, window, cx, |_, _| Clock { start: Instant::now(), pending: None });
    let speed = settings.pace.speed().max(f32::EPSILON);
    let scaled = move |d: Duration| d.div_f32(speed);
    let phase = phase_at(state.read(cx).start.elapsed(), scaled(period));
    if state.read(cx).pending.is_none() {
        let weak = state.downgrade();
        let task = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(scaled(interval)).await;
            cx.update(|window, cx| {
                weak.update(cx, |clock, _| clock.pending = None).ok();
                window.refresh();
            })
            .ok();
        });
        state.update(cx, |clock, _| clock.pending = Some(task));
    }
    Some(phase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::LoopShape;

    fn spec(redraw_ms: u32) -> LoopSpec {
        LoopSpec { period_ms: 800, shape: LoopShape::Spin, redraw_ms }
    }

    #[test]
    fn phase_wraps_each_period() {
        let period = Duration::from_millis(1000);
        assert_eq!(phase_at(Duration::from_millis(250), period), 0.25);
        assert!(phase_at(Duration::from_millis(1250), period) - 0.25 < 1e-4);
        assert_eq!(phase_at(Duration::ZERO, Duration::ZERO), 0.0);
    }

    #[test]
    fn redraw_is_the_larger_of_component_and_theme() {
        let theme = Motion::Loop(spec(50));
        assert_eq!(redraw_interval(spec(100), theme), Duration::from_millis(100));
        assert_eq!(redraw_interval(spec(20), theme), Duration::from_millis(50));
        assert_eq!(redraw_interval(spec(0), Motion::Off), Duration::from_millis(1));
    }
}
