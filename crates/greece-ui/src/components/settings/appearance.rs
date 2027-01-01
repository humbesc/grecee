//! Appearance settings: a plain value and a panel that edits it.
//!
//! Single responsibility: describe the user's look-and-feel choices
//! ([`AppearanceSettings`]) and let the user edit them
//! ([`AppearanceSettingsPanel`]). The panel is controlled: it shows the value
//! it is given and reports the next one through `on_change`. It never touches
//! the theme; the application decides when to call
//! [`AppearanceSettings::apply`] and whether to store the value.
//!
//! Keyboard: Tab moves between rows. Arrows operate tabs and sliders; Space
//! toggles a switch or presses a button.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ElementId, Role, Window, WindowAppearance, div, px};

use super::rows::{Change, Rows};
use crate::motion::{MotionPace, ReduceMotion, set_motion_pace, set_reduce_motion};
use crate::msg::Msg;
use crate::theme::{
    MAX_SCALE, MIN_SCALE, Rounding, RowSize, Theme, ThemeContextExt as _, ThemeOverrides, set_theme,
};

/// Smallest window opacity the panel offers.
pub(super) const MIN_OPACITY: f32 = 0.2;

/// Which palette to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeChoice {
    /// The light palette.
    #[default]
    Light,
    /// The dark palette.
    Dark,
    /// Follow the operating system. Without a reported preference, dark.
    System,
}

impl ThemeChoice {
    pub(super) const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::System];

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Light => "greece-settings-theme-light",
            Self::Dark => "greece-settings-theme-dark",
            Self::System => "greece-settings-theme-system",
        }
    }
}

/// The user's appearance choices. It has no persistence: the application
/// stores and restores it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppearanceSettings {
    /// The palette.
    pub theme: ThemeChoice,
    /// Interface scale, 0.5 to 2.0.
    pub scale: f32,
    /// Corner rounding.
    pub rounding: Rounding,
    /// Row density.
    pub row_size: RowSize,
    /// Window opacity, 0.2 to 1.0. Only matters for a transparent window.
    pub opacity: f32,
    /// Frosted surfaces on or off.
    pub blur: bool,
    /// Instant animations.
    pub reduce_motion: bool,
    /// Animation speed.
    pub motion_pace: MotionPace,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::Light,
            scale: 1.0,
            rounding: Rounding::default(),
            row_size: RowSize::default(),
            opacity: 1.0,
            blur: true,
            reduce_motion: false,
            motion_pace: MotionPace::default(),
        }
    }
}

impl AppearanceSettings {
    /// Returns the value with every field held inside its range.
    pub fn clamped(mut self) -> Self {
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(MIN_SCALE, MAX_SCALE)
        } else {
            1.0
        };
        self.opacity = if self.opacity.is_finite() {
            self.opacity.clamp(MIN_OPACITY, 1.0)
        } else {
            1.0
        };
        self
    }

    /// Builds the theme these settings describe, on top of `current` (so the
    /// window's own `transparent` flag is kept).
    pub fn theme_for(&self, current: &Theme, appearance: WindowAppearance) -> Theme {
        let me = self.clamped();
        let dark = match me.theme {
            ThemeChoice::Light => false,
            ThemeChoice::Dark => true,
            ThemeChoice::System => !matches!(
                appearance,
                WindowAppearance::Light | WindowAppearance::VibrantLight
            ),
        };
        let base = if dark { Theme::dark() } else { Theme::light() };
        let metrics = current
            .metrics
            .with_scale(me.scale)
            .with_rounding(me.rounding)
            .with_row_size(me.row_size);
        let mut theme = base.with_overrides(&ThemeOverrides {
            metrics: Some(metrics),
            opacity: Some(me.opacity),
            blur: Some(me.blur),
            ..ThemeOverrides::new()
        });
        theme.transparent = current.transparent;
        theme
    }

    /// Installs the theme with the cross-fade and sets the motion preferences.
    /// Calling it again with the same value changes nothing visible.
    pub fn apply(&self, cx: &mut App) {
        let me = self.clamped();
        let theme = me.theme_for(cx.theme(), cx.window_appearance());
        set_theme(theme, cx);
        set_motion_pace(cx, me.motion_pace);
        set_reduce_motion(
            cx,
            if me.reduce_motion {
                ReduceMotion::Reduce
            } else {
                ReduceMotion::NoPreference
            },
        );
    }
}

/// A labeled editor for [`AppearanceSettings`].
#[derive(IntoElement)]
pub struct AppearanceSettingsPanel {
    id: ElementId,
    value: AppearanceSettings,
    on_change: Option<Change>,
}

impl AppearanceSettingsPanel {
    /// Creates a panel with a stable id and the current settings.
    pub fn new(id: impl Into<ElementId>, value: AppearanceSettings) -> Self {
        Self {
            id: id.into(),
            value: value.clamped(),
            on_change: None,
        }
    }

    /// Reports the next settings whenever the user edits one.
    pub fn on_change(
        mut self,
        handler: impl Fn(AppearanceSettings, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for AppearanceSettingsPanel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let transparent = cx.theme().transparent;
        let spacing = cx.theme().metrics.spacing_3;
        let rows = Rows {
            id: self.id.clone(),
            v: self.value,
            change: self.on_change,
            spacing,
            transparent,
        };
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(Msg::key("greece-settings-appearance").resolve())
            .flex()
            .flex_col()
            .gap(px(spacing))
            .child(rows.theme(cx))
            .child(rows.scale(cx))
            .child(rows.rounding(cx))
            .child(rows.size(cx))
            .child(rows.opacity(cx))
            .child(rows.blur(cx))
            .child(rows.reduce(cx))
            .child(rows.pace(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamped_holds_ranges_and_repairs_nan() {
        let s = AppearanceSettings {
            scale: 9.0,
            opacity: f32::NAN,
            ..Default::default()
        }
        .clamped();
        assert_eq!(s.scale, MAX_SCALE);
        assert_eq!(s.opacity, 1.0);
        let s = AppearanceSettings {
            scale: 0.0,
            opacity: 0.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!((s.scale, s.opacity), (MIN_SCALE, MIN_OPACITY));
    }

    #[test]
    fn theme_for_maps_every_field() {
        let s = AppearanceSettings {
            theme: ThemeChoice::System,
            scale: 1.5,
            rounding: Rounding::Square,
            row_size: RowSize::Compact,
            opacity: 0.5,
            blur: false,
            ..Default::default()
        };
        let mut current = Theme::light();
        current.transparent = true;
        let t = s.theme_for(&current, WindowAppearance::Dark);
        assert!(t.is_dark && t.transparent && !t.blur);
        assert_eq!(t.opacity, 0.5);
        assert_eq!(t.metrics.scale, 1.5);
        assert_eq!(t.metrics.rounding, Rounding::Square);
        assert_eq!(t.metrics.row_size, RowSize::Compact);
        assert!(!s.theme_for(&current, WindowAppearance::Light).is_dark);
    }
}
