//! An indeterminate loading indicator.
//!
//! Responsibility: draw a ring of dots whose brightness trails around the
//! ring, and announce it as a progress indicator.
//!
//! Layer: none, it draws on whatever it sits on. Motion: one turn lasts
//! [`TURN_MS`] at normal pace and the ring redraws once per dot step, so it
//! never redraws every frame. It is an ambient `Motion::Loop`: with reduced
//! motion, or a theme that turns ambient motion off, the ring is still.
//!
//! ```ignore
//! Spinner::new().size(px(24.0)).label("greece-loading").show_label(true)
//! ```

use gpui::prelude::*;
use gpui::{App, ElementId, Pixels, Role, Window, div, px};

use crate::motion::ambient_phase;
use crate::theme::{LoopShape, LoopSpec};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// Dots in the ring.
const DOTS: usize = 8;
/// One full turn at normal pace, in milliseconds.
const TURN_MS: u64 = 800;
/// A dot's diameter as a share of the ring's size.
const DOT_SHARE: f32 = 0.2;
/// The dimmest dot of the trail.
const DIMMEST: f32 = 0.2;

/// Opacity of dot `index` when the bright head sits at `phase` of the turn.
fn dot_opacity(index: usize, phase: f32) -> f32 {
    let head = (phase * DOTS as f32) as usize % DOTS;
    let behind = (head + DOTS - index) % DOTS;
    1.0 - (1.0 - DIMMEST) * behind as f32 / (DOTS - 1) as f32
}

/// An indeterminate loading indicator.
#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    size: Option<Pixels>,
    label: Option<Msg>,
    show_label: bool,
}

impl Spinner {
    /// Creates a spinner with the default accessible "Loading…" label.
    pub fn new() -> Self {
        Self {
            id: "greece-spinner".into(),
            size: None,
            label: None,
            show_label: false,
        }
    }

    /// Creates a spinner with an explicit stable id.
    pub fn with_id(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            ..Self::new()
        }
    }

    /// Sets a stable element id.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Overrides the ring size.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the accessible label. A `&'static str` is an i18n key.
    pub fn label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets whether the label is also drawn as text.
    pub fn show_label(mut self, show: bool) -> Self {
        self.show_label = show;
        self
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Spinner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let spec = LoopSpec {
            period_ms: TURN_MS as u32,
            shape: LoopShape::Spin,
            redraw_ms: (TURN_MS / DOTS as u64) as u32,
        };
        let phase = ambient_phase(window, cx, (self.id.clone(), "turn").into(), spec).unwrap_or(0.0);
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let size = self.size.unwrap_or_else(|| px(metrics.control_height_sm));
        let dot = size * DOT_SHARE;
        let radius = (size - dot) / 2.0;
        let label = self
            .label
            .unwrap_or_else(|| Msg::key("greece-loading"))
            .resolve();
        let accessibility_id = self.id.to_string();

        let ring = (0..DOTS).fold(div().relative().flex_none().size(size), |ring, index| {
            let angle = std::f32::consts::TAU * index as f32 / DOTS as f32;
            ring.child(
                div()
                    .absolute()
                    .size(dot)
                    .left(radius + radius * angle.sin())
                    .top(radius - radius * angle.cos())
                    .rounded(px(metrics.radius_full))
                    .bg(theme.accent)
                    .opacity(dot_opacity(index, phase)),
            )
        });

        div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_2))
            .role(Role::ProgressIndicator)
            .aria_label(label.clone())
            .child(ring)
            .when(self.show_label, |this| {
                this.child(
                    div()
                        .text_color(theme.text_secondary)
                        .text_size(px(metrics.font_size_md))
                        .child(label),
                )
            })
    }
}

/// Convenience constructor for a [`Spinner`].
pub fn spinner() -> Spinner {
    Spinner::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_is_brightest_and_the_trail_fades_behind_it() {
        // Phase 0: head is dot 0.
        assert_eq!(dot_opacity(0, 0.0), 1.0);
        assert!((dot_opacity(DOTS - 1, 0.0) - (1.0 - 0.8 / 7.0)).abs() < 1e-5);
        assert!((dot_opacity(1, 0.0) - DIMMEST).abs() < 1e-5);
    }

    #[test]
    fn the_head_moves_with_the_phase() {
        assert_eq!(dot_opacity(3, 3.0 / DOTS as f32), 1.0);
    }
}
