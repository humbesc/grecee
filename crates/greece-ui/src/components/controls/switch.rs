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

use gpui::{App, ElementId, Role, StyleRefinement, Window, div, px};

use super::toggle::Toggle;
use crate::Block;
use crate::components::style::StateStyle;
use crate::blocks::motion::{Animator, Transitions};
use crate::blocks::Scope;
use crate::msg::Msg;
use crate::theme::{Intent, ThemeContextExt as _};

/// How far the State channel of a chosen control has moved: `0.0` off, `1.0` on.
///
/// Shares the control's keyed animator (`Slot::Motion`) with `ControlData::wire`, so the
/// level defaults (`Transitions::chosen`) apply. With reduced motion, a theme with motion
/// off or a caller `.still()` there is no channel and the value is the target at once.
// shortcut: uses `Transitions::chosen()`, not the caller's set on the toggle; upgrade when
// `Toggle` exposes its animator (REQUEST in /tmp/greece-reports/requests.md).
pub(super) fn state_amount(id: &ElementId, on: bool, window: &mut Window, cx: &mut App) -> f32 {
    let target = f32::from(u8::from(on));
    let scope = Scope::new(id);
    let rest = move |intent| if intent == Intent::State { target } else { 0.0 };
    let Some(animator) = Animator::get(&scope, &Transitions::chosen(), rest, window, cx) else {
        return target;
    };
    animator.update(cx, |a, cx| {
        if !a.drives(Intent::State) {
            return target;
        }
        a.set(Intent::State, target);
        a.tick(window, cx);
        a.amount(Intent::State)
    })
}

/// Left edge of the thumb between its `off` and `on` edges, for `position` in `0..=1`.
fn thumb_left(position: f32, off: f32, on: f32) -> f32 {
    off + (on - off) * position
}

/// A controlled on/off switch.
///
/// Clicking reports `!on` through `on_change`; the application updates state.
#[derive(IntoElement, Block)]
#[block(level = Chosen, via = toggle)]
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
        let position = state_amount(self.toggle.id(), self.on, window, cx).clamp(0.0, 1.0);
        let thumb_selector = format!("{}-thumb", self.toggle.id());
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let track_height = px(metrics.control_height_sm);
        let track_width = px(metrics.control_height_sm * 2.0);
        let thumb_size = px(metrics.control_height_sm - metrics.border_width * 2.0);
        let layer = |on: bool| {
            StyleRefinement::default()
                .border_color(if on { theme.accent } else { theme.border })
                .bg(if on { theme.accent } else { theme.surface_active })
        };
        let track_style = StateStyle::new()
            .default(
                StateStyle::blend(&layer(false), &layer(true), position).w(track_width)
                    .h(track_height)
                    .flex_none()
                    .items_center()
                    .rounded(px(metrics.radius_full))
                    .border(px(metrics.border_width)),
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
                        .debug_selector(move || thumb_selector)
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

    #[test]
    fn thumb_left_interpolates() {
        assert_eq!(thumb_left(0.0, 1.0, 21.0), 1.0);
        assert_eq!(thumb_left(1.0, 1.0, 21.0), 21.0);
        assert_eq!(thumb_left(0.5, 1.0, 21.0), 11.0);
    }
}
