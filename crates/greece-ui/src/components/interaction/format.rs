//! Number and time formatting.
//!
//! Responsibility: draw digits that keep their width (so a ticking value does
//! not shake), and turn durations and counts into text.
//!
//! ```ignore
//! Tabular::new(Msg::literal("1 234"));
//! Clock::new("elapsed", Duration::from_secs(75));   // 01:15
//! DurationTotal::new("length", Duration::from_secs(3725)); // 1 h 2 min 5 s
//! ```
//!
//! [`Counter`] counts to a new whole number through the theme's `Content`
//! motion, and shows it at once when content motion is off.
//!
//! Layer: none (text sits on the caller's surface). These are not
//! interactive, so they have no hover, pressed or focus state. Role: `Label`.
//! `Clock` and `DurationTotal` are named by a spoken sentence, never the bare
//! digits. The pure helpers ([`clock_text`], [`grouped`], [`duration_parts`])
//! have no GPUI dependency.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    App, ElementId, FontFeatureTag, FontFeatures, Hsla, Pixels, Role, SharedString, Window, div,
};

use crate::blocks::{Rolling, Scope, Slot, glides};
use crate::motion::{FrameClock, MotionContextExt as _};
use crate::msg::Msg;
use crate::theme::Intent;
use crate::theme::ThemeContextExt as _;

/// Text as `mm:ss`, or `hh:mm:ss` from one hour on. Fractions are dropped.
pub fn clock_text(duration: Duration) -> String {
    let (h, m, s) = duration_parts(duration);
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Splits a duration into whole hours, minutes (0 to 59) and seconds (0 to 59).
pub fn duration_parts(duration: Duration) -> (u64, u64, u64) {
    let total = duration.as_secs();
    (total / 3600, total / 60 % 60, total % 60)
}

/// Writes `value` with `separator` between groups of three digits.
///
/// shortcut: the caller supplies the separator, there is no locale table yet.
/// Upgrade when the app needs locale digit grouping.
pub fn grouped(value: i64, separator: &str) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if value < 0 {
        out.push('-');
    }
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(separator);
        }
        out.push(ch);
    }
    out
}

/// The OpenType tabular-number feature set.
fn tabular_features() -> FontFeatures {
    FontFeatures::new([(FontFeatureTag::expect_valid(*b"tnum"), 1)])
}

/// Message for a duration written short, such as `1 h 2 min 5 s`.
/// Leading zero units are left out; zero seconds alone reads `0 s`.
pub fn duration_short(duration: Duration) -> Msg {
    let (h, m, s) = duration_parts(duration);
    let key = match (h > 0, m > 0) {
        (true, _) => "greece-format-duration-hms",
        (false, true) => "greece-format-duration-ms",
        _ => "greece-format-duration-s",
    };
    Msg::key(key)
        .arg("hours", h as i64)
        .arg("minutes", m as i64)
        .arg("seconds", s as i64)
}

/// Message for a duration written out for a screen reader, such as
/// `1 hour, 2 minutes, 5 seconds`.
pub fn duration_spoken(duration: Duration) -> Msg {
    let (h, m, s) = duration_parts(duration);
    let key = match (h > 0, m > 0) {
        (true, _) => "greece-format-spoken-hms",
        (false, true) => "greece-format-spoken-ms",
        _ => "greece-format-spoken-s",
    };
    Msg::key(key)
        .arg("hours", h as i64)
        .arg("minutes", m as i64)
        .arg("seconds", s as i64)
}

/// One line of fixed-width digits in the theme text color.
fn line(
    id: ElementId,
    text: SharedString,
    spoken: SharedString,
    color: Option<Hsla>,
    size: Option<Pixels>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let accessibility_id = id.to_string();
    div()
        .id(id)
        .accessibility_id(accessibility_id)
        .role(Role::Label)
        .aria_label(spoken)
        .text_color(color.unwrap_or(theme.text_primary))
        .text_size(size.unwrap_or(gpui::px(theme.metrics.font_size_md)))
        .font_features(tabular_features())
        .child(text)
}

/// Text whose digits all have the same width.
#[derive(IntoElement)]
pub struct Tabular {
    id: ElementId,
    text: Msg,
    spoken: Option<Msg>,
    color: Option<Hsla>,
    size: Option<Pixels>,
}

impl Tabular {
    /// Shows `text` with tabular numbers.
    pub fn new(text: impl Into<Msg>) -> Self {
        let text = text.into();
        let id = match &text {
            Msg::Key { key, .. } => format!("greece-tabular:{key}"),
            Msg::Literal(t) => format!("greece-tabular:{t}"),
        };
        Self {
            id: id.into(),
            text,
            spoken: None,
            color: None,
            size: None,
        }
    }

    /// Sets a stable element id.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Sets what assistive technology reads instead of the visible text.
    pub fn spoken(mut self, spoken: impl Into<Msg>) -> Self {
        self.spoken = Some(spoken.into());
        self
    }

    /// Overrides the theme text color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Overrides the themed size.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for Tabular {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text = self.text.resolve();
        let spoken = self.spoken.map_or_else(|| text.clone(), |m| m.resolve());
        line(self.id, text, spoken, self.color, self.size, cx)
    }
}

/// A duration as `mm:ss` or `hh:mm:ss`, in tabular digits.
#[derive(IntoElement)]
pub struct Clock {
    id: ElementId,
    duration: Duration,
    color: Option<Hsla>,
    size: Option<Pixels>,
}

impl Clock {
    /// Shows `duration` as a clock reading.
    pub fn new(id: impl Into<ElementId>, duration: Duration) -> Self {
        Self {
            id: id.into(),
            duration,
            color: None,
            size: None,
        }
    }

    /// Overrides the theme text color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Overrides the themed size.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for Clock {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let spoken = duration_spoken(self.duration).resolve();
        let text = clock_text(self.duration).into();
        line(self.id, text, spoken, self.color, self.size, cx)
    }
}

/// A duration written with units, such as `1 h 2 min 5 s`, in tabular digits.
#[derive(IntoElement)]
pub struct DurationTotal {
    id: ElementId,
    duration: Duration,
    color: Option<Hsla>,
    size: Option<Pixels>,
}

impl DurationTotal {
    /// Shows `duration` with units.
    pub fn new(id: impl Into<ElementId>, duration: Duration) -> Self {
        Self {
            id: id.into(),
            duration,
            color: None,
            size: None,
        }
    }

    /// Overrides the theme text color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Overrides the themed size.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for DurationTotal {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text = duration_short(self.duration).resolve();
        let spoken = duration_spoken(self.duration).resolve();
        line(self.id, text, spoken, self.color, self.size, cx)
    }
}

/// A whole number in tabular digits that counts to its value when it changes.
#[derive(IntoElement)]
pub struct Counter {
    id: ElementId,
    value: i64,
    color: Option<Hsla>,
    size: Option<Pixels>,
}

impl Counter {
    /// Shows `value`; `id` keys the count state.
    pub fn new(id: impl Into<ElementId>, value: i64) -> Self {
        Self { id: id.into(), value, color: None, size: None }
    }

    /// Overrides the theme text color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Overrides the themed size.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for Counter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let settings = cx.motion_settings();
        let theme = cx.theme().motion.clone();
        let target = self.value;
        let shown = if glides(&theme, &settings) {
            let motion = theme.get(Intent::Content);
            let state = Scope::new(&self.id).slot(Slot::Part("count"), window, cx, |_, _| {
                (Rolling::new(target as f64, motion), FrameClock::new())
            });
            let (value, moving) = state.update(cx, |(rolling, clock), _| {
                rolling.set(target as f64);
                let moving = rolling.advance(clock.tick(std::time::Instant::now()), &settings);
                if !moving {
                    *clock = FrameClock::new();
                }
                (rolling.value(), moving)
            });
            if moving {
                window.request_animation_frame();
            }
            value
        } else {
            target
        };
        let text: SharedString = shown.to_string().into();
        line(self.id, text.clone(), text, self.color, self.size, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_switches_to_hours_at_one_hour() {
        assert_eq!(clock_text(Duration::from_secs(0)), "00:00");
        assert_eq!(clock_text(Duration::from_secs(75)), "01:15");
        assert_eq!(clock_text(Duration::from_secs(3599)), "59:59");
        assert_eq!(clock_text(Duration::from_secs(3725)), "01:02:05");
        assert_eq!(clock_text(Duration::from_secs(100 * 3600)), "100:00:00");
    }

    #[test]
    fn grouped_puts_a_separator_every_three_digits() {
        assert_eq!(grouped(0, ","), "0");
        assert_eq!(grouped(999, ","), "999");
        assert_eq!(grouped(1000, ","), "1,000");
        assert_eq!(grouped(-1234567, " "), "-1 234 567");
    }
}
