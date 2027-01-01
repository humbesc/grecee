//! Pulsing placeholder shapes and an initials placeholder.
//!
//! Responsibility: draw a quiet shape that stands in for content still
//! loading. Layer: `ground` tint (`control_quiet`). Motion: the shape fades
//! between full and [`PULSE_FLOOR`] opacity once per [`PULSE_MS`] and redraws
//! at most once per [`REDRAW_MS`]; with reduced motion it is still.
//!
//! A skeleton is decorative and has no role: put the loading label on the
//! container that holds the shapes.
//!
//! ```ignore
//! Skeleton::new("line").width(px(200.0))
//! Initials::new("who", Msg::literal("Ada Lovelace"))
//! ```

use std::time::Duration;

use gpui::prelude::*;
use gpui::{AbsoluteLength, App, ElementId, Pixels, Role, Window, div, px};

use super::ticker::{loop_phase, wave};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// One pulse, in milliseconds at normal pace.
const PULSE_MS: u64 = 1400;
/// Shortest time between redraws: about 20 frames per second.
const REDRAW_MS: u64 = 50;
/// The dimmest point of the pulse.
const PULSE_FLOOR: f32 = 0.45;
/// Most letters an [`Initials`] placeholder shows.
const MAX_INITIALS: usize = 2;

fn pulse_opacity(phase: f32) -> f32 {
    1.0 - (1.0 - PULSE_FLOOR) * wave(phase)
}

fn pulse(window: &mut Window, cx: &mut App, id: &ElementId) -> f32 {
    let phase = loop_phase(
        window,
        cx,
        (id.clone(), "pulse").into(),
        Duration::from_millis(PULSE_MS),
        Duration::from_millis(REDRAW_MS),
    );
    pulse_opacity(phase)
}

/// A pulsing placeholder bar, block or circle.
#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    width: Option<Pixels>,
    height: Option<Pixels>,
    circle: bool,
}

impl Skeleton {
    /// Creates a full-width text-line placeholder.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            width: None,
            height: None,
            circle: false,
        }
    }

    /// Sets a fixed width. The default is the parent's width.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the height. The default is one line of body text.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Makes a circle with the given diameter.
    pub fn circle(mut self, diameter: Pixels) -> Self {
        self.width = Some(diameter);
        self.height = Some(diameter);
        self.circle = true;
        self
    }
}

impl RenderOnce for Skeleton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let opacity = pulse(window, cx, &self.id);
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let radius = if self.circle {
            metrics.radius_full
        } else {
            metrics.radius_sm
        };
        let height = self.height.unwrap_or(px(metrics.font_size_md));
        div()
            .id(self.id)
            .flex_none()
            .h(height)
            .map(|this| match self.width {
                Some(width) => this.w(width),
                None => this.w_full(),
            })
            .rounded(AbsoluteLength::Pixels(px(radius)))
            .bg(theme.control_quiet)
            .opacity(opacity)
    }
}

/// The capital letters of the first and last word of `name`, at most
/// [`MAX_INITIALS`].
fn initials_of(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next();
    let last = words.next_back();
    first
        .into_iter()
        .chain(last)
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_uppercase)
        .take(MAX_INITIALS)
        .collect()
}

/// A round placeholder showing someone's initials, for an avatar still loading.
#[derive(IntoElement)]
pub struct Initials {
    id: ElementId,
    name: Msg,
    size: Option<Pixels>,
}

impl Initials {
    /// Creates a placeholder for `name`. Use [`Msg::literal`] for a person's name.
    pub fn new(id: impl Into<ElementId>, name: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            size: None,
        }
    }

    /// Sets the diameter. The default is the large control height.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for Initials {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let opacity = pulse(window, cx, &self.id);
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let size = self.size.unwrap_or(px(metrics.control_height_lg));
        let name = self.name.resolve();
        let accessibility_id = self.id.to_string();
        div()
            .id(self.id)
            .accessibility_id(accessibility_id)
            .role(Role::Image)
            .aria_label(name.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(size)
            .rounded(px(metrics.radius_full))
            .bg(theme.control_quiet)
            .text_color(theme.text_secondary)
            .text_size(size * INITIALS_TEXT_SHARE)
            .opacity(opacity)
            .child(initials_of(&name))
    }
}

/// Letter height as a share of the circle's diameter.
const INITIALS_TEXT_SHARE: f32 = 0.4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_use_first_and_last_word() {
        assert_eq!(initials_of("Ada Lovelace"), "AL");
        assert_eq!(initials_of("ada king lovelace"), "AL");
        assert_eq!(initials_of("plato"), "P");
        assert_eq!(initials_of("  "), "");
    }

    #[test]
    fn pulse_stays_between_floor_and_full() {
        for step in 0..=20 {
            let value = pulse_opacity(step as f32 / 20.0);
            assert!((PULSE_FLOOR - 1e-5..=1.0 + 1e-5).contains(&value));
        }
    }
}
