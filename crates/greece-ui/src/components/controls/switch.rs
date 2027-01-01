//! Controlled switch: a track with a thumb that slides.
//!
//! Responsibility: draw the track and animate the thumb;
//! the row, labels, states and wiring come from the shared `Toggle`.
//!
//! Layer: sits on whatever surface holds it. States: default, hover, pressed,
//! focus-visible, disabled, on, off. The thumb follows `Springs::snappy` and
//! jumps when motion is reduced.
//!
//! Keyboard: Tab focuses, Space (or Enter) flips the switch.
//!
//! ```ignore
//! Switch::new("wifi", on)
//!     .label("greece-demo-wifi")
//!     .on_change(|next, _window, cx| { /* store `next` */ });
//! ```

use gpui::prelude::*;
use std::time::Instant;

use gpui::{App, ElementId, Role, StyleRefinement, Window, div, px};

use super::toggle::Toggle;
use crate::Block;
use crate::components::style::StateStyle;
use crate::motion::{FrameClock, MotionSettings, Settling, Springs};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// Where the thumb is drawn: `0.0` is off, `1.0` is on. Kept across frames.
struct ThumbState {
    position: Settling,
    clock: FrameClock,
}

impl ThumbState {
    /// Starts at rest at the current value, so a new switch does not slide in.
    fn new(on: bool) -> Self {
        Self {
            position: Springs::snappy(f32::from(u8::from(on))),
            clock: FrameClock::new(),
        }
    }

    /// Moves toward `on` and returns the position and whether to draw again.
    fn tick(&mut self, on: bool, now: Instant, motion: &MotionSettings) -> (f32, bool) {
        self.position.set_target(f32::from(u8::from(on)));
        self.position.advance(self.clock.tick(now), motion);
        (
            self.position.value().clamp(0.0, 1.0),
            !self.position.resting(),
        )
    }
}

/// Left edge of the thumb between its `off` and `on` edges, for `position` in `0..=1`.
fn thumb_left(position: f32, off: f32, on: f32) -> f32 {
    off + (on - off) * position
}

/// A controlled on/off switch.
///
/// Clicking reports `!on` through `on_change`; the application updates state.
#[derive(IntoElement, Block)]
#[block(level = Control, via = toggle)]
pub struct Switch {
    on: bool,
    toggle: Toggle,
}

impl Switch {
    /// Creates a switch with a stable id and controlled on/off state.
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            on,
            toggle: Toggle::new(id, Role::Switch, on),
        }
    }

    /// Sets a visible and accessible label. A `&'static str` is an i18n key.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.toggle = self.toggle.label(label);
        self
    }

    /// Reports the next on/off value.
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.toggle = self.toggle.on_change(handler);
        self
    }

    /// Alias for [`Switch::on_change`].
    pub fn on_toggle(self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change(handler)
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let thumb_state =
            window.use_keyed_state((self.toggle.id().clone(), "thumb"), cx, |_, _| {
                ThumbState::new(self.on)
            });
        let motion = MotionSettings::from_app(cx);
        let (position, again) =
            thumb_state.update(cx, |state, _| state.tick(self.on, Instant::now(), &motion));
        if again {
            window.request_animation_frame();
        }
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let on = self.on;
        let track_height = px(metrics.control_height_sm);
        let track_width = px(metrics.control_height_sm * 2.0);
        let thumb_size = px(metrics.control_height_sm - metrics.border_width * 2.0);
        let track_style = StateStyle::new()
            .default(
                StyleRefinement::default()
                    .w(track_width)
                    .h(track_height)
                    .flex_none()
                    .items_center()
                    .rounded(px(metrics.radius_full))
                    .border(px(metrics.border_width))
                    .border_color(if on { theme.accent } else { theme.border })
                    .bg(if on {
                        theme.accent
                    } else {
                        theme.surface_active
                    }),
            )
            .hover(StyleRefinement::default().border_color(theme.border_hover))
            .pressed(StyleRefinement::default().bg(theme.surface_active))
            .disabled(
                StyleRefinement::default()
                    .bg(theme.surface_hover)
                    .border_color(theme.border),
            );
        self.toggle.render(
            "switch-track",
            track_style,
            move |track, theme, disabled| {
                let metrics = &theme.metrics;
                let thumb_offset = px(metrics.border_width);
                track.child(
                    div()
                        .size(thumb_size)
                        .mt(px(metrics.spacing_0))
                        .ml(px(thumb_left(
                            position,
                            thumb_offset.as_f32(),
                            (track_width - thumb_size - thumb_offset * 2.0).as_f32(),
                        )))
                        .rounded(px(metrics.radius_full))
                        .bg(if disabled {
                            theme.text_disabled
                        } else {
                            theme.accent_foreground
                        }),
                )
            },
            window,
            cx,
        )
    }
}

/// Convenience constructor for a controlled [`Switch`].
pub fn switch(id: impl Into<ElementId>, on: bool) -> Switch {
    Switch::new(id, on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{MotionPace, ReduceMotion};

    #[test]
    fn thumb_left_interpolates() {
        assert_eq!(thumb_left(0.0, 1.0, 21.0), 1.0);
        assert_eq!(thumb_left(1.0, 1.0, 21.0), 21.0);
        assert_eq!(thumb_left(0.5, 1.0, 21.0), 11.0);
    }

    #[test]
    fn thumb_slides_then_rests_and_reduced_motion_jumps() {
        let t0 = Instant::now();
        let calm = MotionSettings::new(MotionPace::Default, ReduceMotion::NoPreference);
        let mut state = ThumbState::new(false);
        assert_eq!(state.tick(false, t0, &calm), (0.0, false));
        let (mid, again) = state.tick(true, t0 + std::time::Duration::from_millis(16), &calm);
        assert!(mid > 0.0 && mid < 1.0 && again);

        let reduced = MotionSettings::new(MotionPace::Default, ReduceMotion::Reduce);
        let mut state = ThumbState::new(false);
        state.tick(false, t0, &reduced);
        let (end, again) = state.tick(true, t0 + std::time::Duration::from_millis(16), &reduced);
        assert_eq!((end, again), (1.0, false));
    }
}
