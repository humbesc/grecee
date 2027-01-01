//! A capped redraw clock for looping animations.
//!
//! Responsibility: tell a looping component where it is in its cycle and ask
//! for the next redraw no sooner than a fixed interval, so a skeleton or a
//! spinner never redraws every frame. With reduced motion the phase stays at
//! zero and nothing is scheduled.

use std::time::{Duration, Instant};

use gpui::{App, ElementId, Task, Window};

use crate::motion::MotionSettings;

/// Position in a loop, `0.0..1.0`, after `elapsed` with a cycle of `period`.
pub(crate) fn phase_at(elapsed: Duration, period: Duration) -> f32 {
    if period.is_zero() {
        return 0.0;
    }
    (elapsed.as_secs_f32() / period.as_secs_f32()).fract()
}

/// A smooth rise and fall: `0.0` at phase 0, `1.0` at phase 0.5, `0.0` at 1.
pub(crate) fn wave(phase: f32) -> f32 {
    0.5 - 0.5 * (phase * std::f32::consts::TAU).cos()
}

struct Clock {
    start: Instant,
    pending: Option<Task<()>>,
}

/// The phase of a loop that lasts `period` at normal pace, redrawn at most
/// once per `interval`. `id` keys the clock, so each animated element has one.
pub(crate) fn loop_phase(
    window: &mut Window,
    cx: &mut App,
    id: ElementId,
    period: Duration,
    interval: Duration,
) -> f32 {
    let motion = MotionSettings::from_app(cx);
    if motion.reduce_motion.is_active() {
        return 0.0;
    }
    let state = window.use_keyed_state(id, cx, |_, _| Clock {
        start: Instant::now(),
        pending: None,
    });
    let speed = motion.pace.speed().max(f32::EPSILON);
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
    phase
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_wraps_each_period() {
        let period = Duration::from_millis(1000);
        assert_eq!(phase_at(Duration::from_millis(250), period), 0.25);
        assert!(phase_at(Duration::from_millis(1250), period) - 0.25 < 1e-4);
        assert_eq!(phase_at(Duration::ZERO, Duration::ZERO), 0.0);
    }

    #[test]
    fn wave_peaks_in_the_middle() {
        assert!(wave(0.0).abs() < 1e-6);
        assert!((wave(0.5) - 1.0).abs() < 1e-6);
        assert!(wave(1.0).abs() < 1e-5);
    }
}
