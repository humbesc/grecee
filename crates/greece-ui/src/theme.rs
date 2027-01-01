//! Theme and metrics globals.
//!
//! `Theme` holds color tokens and `Metrics` holds spacing, radius, row-height,
//! and typography scales. Both are exposed through the [`ThemeState`] GPUI
//! global via [`ThemeContextExt`]. Runtime switching through
//! [`set_theme`] bumps a generation counter and records a cross-fade that
//! callers can sample with [`ThemeContextExt::theme_crossfade_opacity`]. The
//! `greece` facade installs a `greece-core` motion driver for that hook, so
//! the opacity curve uses the same motion primitives as other transitions
//! without making `greece-ui` depend on core.

use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use gpui::{App, Global, Hsla, Pixels, px};

/// Name of the built-in light theme.
pub const LIGHT_THEME: &str = "light";
/// Name of the built-in dark theme.
pub const DARK_THEME: &str = "dark";
/// Default duration of the theme cross-fade.
pub const DEFAULT_CROSSFADE_DURATION: Duration = Duration::from_millis(180);

fn color(hex: u32) -> Hsla {
    gpui::rgb(hex).into()
}

/// Spacing, radii, row heights, and typography scales.
#[derive(Clone, Debug, PartialEq)]
pub struct Metrics {
    pub spacing_0: f32,
    pub spacing_1: f32,
    pub spacing_2: f32,
    pub spacing_3: f32,
    pub spacing_4: f32,
    pub spacing_5: f32,
    pub spacing_6: f32,
    pub radius_sm: f32,
    pub radius_md: f32,
    pub radius_lg: f32,
    pub radius_full: f32,
    pub border_width: f32,
    pub row_height_sm: f32,
    pub row_height_md: f32,
    pub row_height_lg: f32,
    pub control_height_sm: f32,
    pub control_height_md: f32,
    pub font_size_xs: f32,
    pub font_size_sm: f32,
    pub font_size_md: f32,
    pub font_size_lg: f32,
    pub font_size_xl: f32,
    pub font_size_title: f32,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            spacing_0: 0.0,
            spacing_1: 4.0,
            spacing_2: 8.0,
            spacing_3: 12.0,
            spacing_4: 16.0,
            spacing_5: 24.0,
            spacing_6: 32.0,
            radius_sm: 4.0,
            radius_md: 8.0,
            radius_lg: 12.0,
            radius_full: 9999.0,
            border_width: 1.0,
            row_height_sm: 28.0,
            row_height_md: 36.0,
            row_height_lg: 44.0,
            control_height_sm: 28.0,
            control_height_md: 36.0,
            font_size_xs: 11.0,
            font_size_sm: 12.0,
            font_size_md: 14.0,
            font_size_lg: 16.0,
            font_size_xl: 20.0,
            font_size_title: 28.0,
        }
    }
}

impl Metrics {
    /// Returns a spacing step in logical pixels.
    pub fn spacing(&self, step: u8) -> f32 {
        match step {
            0 => self.spacing_0,
            1 => self.spacing_1,
            2 => self.spacing_2,
            3 => self.spacing_3,
            4 => self.spacing_4,
            5 => self.spacing_5,
            6 => self.spacing_6,
            _ => self.spacing_6,
        }
    }

    /// Returns a spacing step as GPUI pixels.
    pub fn spacing_px(&self, step: u8) -> Pixels {
        px(self.spacing(step))
    }
}

/// Color tokens for a Greece theme.
///
/// Components should read every color, radius, and spacing value from
/// `cx.theme()` / `cx.metrics()` rather than hardcoding literals.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub name: String,
    pub is_dark: bool,
    pub metrics: Metrics,
    pub background: Hsla,
    pub surface: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    pub border: Hsla,
    pub border_focused: Hsla,
    /// Line drawn along a resize handle at rest. Defaults to the border color.
    pub resize_handle: Hsla,
    /// Fill of a resize handle while hovered or dragged.
    pub resize_handle_hover: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_disabled: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_foreground: Hsla,
    pub destructive: Hsla,
    pub destructive_foreground: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub overlay: Hsla,
    pub focus_ring: Hsla,
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

impl Theme {
    /// Built-in light theme.
    pub fn light() -> Self {
        Self {
            name: LIGHT_THEME.to_string(),
            is_dark: false,
            metrics: Metrics::default(),
            background: color(0xF5F5F7),
            surface: color(0xFFFFFF),
            surface_hover: color(0xEEEEF1),
            surface_active: color(0xE2E2E7),
            border: color(0xD7D7DD),
            border_focused: color(0x2F6FEB),
            resize_handle: color(0xD7D7DD),
            resize_handle_hover: color(0x2F6FEB).opacity(0.35),
            text_primary: color(0x1B1B1F),
            text_secondary: color(0x5D5D66),
            text_disabled: color(0xA0A0A8),
            accent: color(0x2F6FEB),
            accent_hover: color(0x255FCC),
            accent_foreground: color(0xFFFFFF),
            destructive: color(0xD92D20),
            destructive_foreground: color(0xFFFFFF),
            success: color(0x12805C),
            warning: color(0xB54708),
            overlay: gpui::rgba(0x00000066).into(),
            focus_ring: color(0x2F6FEB),
        }
    }

    /// Built-in dark theme.
    pub fn dark() -> Self {
        Self {
            name: DARK_THEME.to_string(),
            is_dark: true,
            metrics: Metrics::default(),
            background: color(0x101013),
            surface: color(0x19191D),
            surface_hover: color(0x232329),
            surface_active: color(0x2D2D35),
            border: color(0x34343C),
            border_focused: color(0x7AA2FF),
            resize_handle: color(0x34343C),
            resize_handle_hover: color(0x7AA2FF).opacity(0.35),
            text_primary: color(0xF2F2F5),
            text_secondary: color(0xA7A7B2),
            text_disabled: color(0x63636D),
            accent: color(0x7AA2FF),
            accent_hover: color(0x97B6FF),
            accent_foreground: color(0x101426),
            destructive: color(0xFF6B61),
            destructive_foreground: color(0x240D0A),
            success: color(0x57D39C),
            warning: color(0xFDB022),
            overlay: gpui::rgba(0x00000099).into(),
            focus_ring: color(0x7AA2FF),
        }
    }

    /// Looks up a built-in theme by name (`light` or `dark`).
    pub fn by_name(name: &str) -> Option<Self> {
        match name {
            LIGHT_THEME => Some(Self::light()),
            DARK_THEME => Some(Self::dark()),
            _ => None,
        }
    }

    /// Returns a copy of this theme with `overrides` applied.
    pub fn with_overrides(&self, overrides: &ThemeOverrides) -> Self {
        overrides.apply_to(self)
    }

    /// Installs this theme as the active GPUI global.
    pub fn register(self, cx: &mut App) {
        cx.set_global(ThemeState::new(self));
    }
}

/// A partial theme override.
///
/// Every field is optional. `apply_to` leaves tokens without an override at
/// their base-theme values, so a user can customize a single accent color
/// without clobbering the rest of the light or dark palette.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThemeOverrides {
    pub metrics: Option<Metrics>,
    pub background: Option<Hsla>,
    pub surface: Option<Hsla>,
    pub surface_hover: Option<Hsla>,
    pub surface_active: Option<Hsla>,
    pub border: Option<Hsla>,
    pub border_focused: Option<Hsla>,
    pub resize_handle: Option<Hsla>,
    pub resize_handle_hover: Option<Hsla>,
    pub text_primary: Option<Hsla>,
    pub text_secondary: Option<Hsla>,
    pub text_disabled: Option<Hsla>,
    pub accent: Option<Hsla>,
    pub accent_hover: Option<Hsla>,
    pub accent_foreground: Option<Hsla>,
    pub destructive: Option<Hsla>,
    pub destructive_foreground: Option<Hsla>,
    pub success: Option<Hsla>,
    pub warning: Option<Hsla>,
    pub overlay: Option<Hsla>,
    pub focus_ring: Option<Hsla>,
}

impl ThemeOverrides {
    /// Creates an empty override set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Merges the set fields into `base`, leaving every unset field untouched.
    pub fn apply_to(&self, base: &Theme) -> Theme {
        let mut theme = base.clone();
        macro_rules! apply {
            ($($field:ident),+ $(,)?) => {
                $(
                    if let Some(value) = self.$field {
                        theme.$field = value;
                    }
                )+
            };
        }
        apply!(
            background,
            surface,
            surface_hover,
            surface_active,
            border,
            border_focused,
            resize_handle,
            resize_handle_hover,
            text_primary,
            text_secondary,
            text_disabled,
            accent,
            accent_hover,
            accent_foreground,
            destructive,
            destructive_foreground,
            success,
            warning,
            overlay,
            focus_ring,
        );
        if let Some(metrics) = &self.metrics {
            theme.metrics = metrics.clone();
        }
        theme
    }

    /// Alias for [`ThemeOverrides::apply_to`].
    pub fn merge(&self, base: &Theme) -> Theme {
        self.apply_to(base)
    }
}

/// The cross-fade snapshot recorded when a theme is installed.
///
/// `from` is the previous theme. `opacity()` eases from 0 to 1 over
/// `duration`; elements that draw both palettes can sample it to blend.
#[derive(Clone, Debug)]
pub struct ThemeCrossfade {
    pub generation: u64,
    pub started_at: Instant,
    pub duration: Duration,
    pub from: Theme,
}

impl ThemeCrossfade {
    /// Linear progress through the cross-fade in the range `0.0..=1.0`.
    pub fn progress(&self) -> f32 {
        if self.duration.is_zero() {
            return 1.0;
        }
        (self.started_at.elapsed().as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0)
    }

    /// Smooth-step eased opacity in the range `0.0..=1.0`.
    pub fn opacity(&self) -> f32 {
        let progress = self.progress();
        progress * progress * (3.0 - 2.0 * progress)
    }

    /// Whether the cross-fade has finished.
    pub fn is_complete(&self) -> bool {
        self.progress() >= 1.0
    }

    /// Samples the cross-fade through the installed motion driver.
    ///
    /// Falls back to the built-in smooth-step easing when no driver is
    /// installed. The result is clamped to `0.0..=1.0`.
    pub fn opacity_with(&self, cx: &App) -> f32 {
        let Some(driver) = crossfade_driver() else {
            return self.opacity();
        };
        let opacity = driver(cx, self);
        if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            self.opacity()
        }
    }
}

/// Computes cross-fade opacity from the active motion settings.
///
/// The facade installs a driver backed by `greece-core` motion primitives. The
/// driver receives the cross-fade snapshot and returns an opacity in
/// `0.0..=1.0`; when no driver is installed, [`ThemeCrossfade::opacity`] is
/// used directly.
pub type CrossfadeDriver = dyn Fn(&App, &ThemeCrossfade) -> f32 + Send + Sync + 'static;

static CROSSFADE_DRIVER: RwLock<Option<Arc<CrossfadeDriver>>> = RwLock::new(None);

/// Installs the process-wide cross-fade driver.
///
/// This is the bridge that lets `greece-ui` use `greece-core` motion without
/// depending on it. Installing a new driver replaces the previous one.
pub fn set_crossfade_driver(driver: impl Fn(&App, &ThemeCrossfade) -> f32 + Send + Sync + 'static) {
    let mut slot = CROSSFADE_DRIVER
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *slot = Some(Arc::new(driver));
}

/// Removes the process-wide cross-fade driver.
pub fn clear_crossfade_driver() {
    let mut slot = CROSSFADE_DRIVER
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *slot = None;
}

fn crossfade_driver() -> Option<Arc<CrossfadeDriver>> {
    CROSSFADE_DRIVER
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// GPUI global holding the active theme and its cross-fade state.
#[derive(Clone, Debug)]
pub struct ThemeState {
    pub theme: Theme,
    pub generation: u64,
    pub crossfade: Option<ThemeCrossfade>,
}

impl Global for ThemeState {}

impl ThemeState {
    /// Creates a state with no cross-fade.
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            generation: 0,
            crossfade: None,
        }
    }
}

fn default_theme() -> &'static Theme {
    use std::sync::OnceLock;
    static DEFAULT: OnceLock<Theme> = OnceLock::new();
    DEFAULT.get_or_init(Theme::light)
}

/// Switches the active theme, bumps the generation, and starts a cross-fade.
///
/// The cross-fade is exposed through [`ThemeState`] and
/// [`ThemeContextExt::theme_crossfade_opacity`] so the facade can connect it to
/// `greece_core::motion::Entrance`. `greece-ui` intentionally does not depend
/// on `greece-core` motion.
pub fn set_theme(theme: Theme, cx: &mut App) {
    let previous = cx
        .try_global::<ThemeState>()
        .map(|state| state.theme.clone())
        .unwrap_or_else(Theme::light);
    let generation = cx
        .try_global::<ThemeState>()
        .map(|state| state.generation.wrapping_add(1))
        .unwrap_or(1);
    let crossfade = ThemeCrossfade {
        generation,
        started_at: Instant::now(),
        duration: DEFAULT_CROSSFADE_DURATION,
        from: previous,
    };

    cx.set_global(ThemeState {
        theme,
        generation,
        crossfade: Some(crossfade),
    });
    cx.refresh_windows();
}

/// Convenience accessors for the active theme and metrics.
pub trait ThemeContextExt {
    /// Returns the active theme, or the built-in light theme before one is
    /// registered.
    fn theme(&self) -> &Theme;

    /// Returns the active metrics, or the built-in default before a theme is
    /// registered.
    fn metrics(&self) -> &Metrics;

    /// Returns the active theme state, if a theme has been registered.
    fn theme_state(&self) -> Option<&ThemeState>;

    /// Returns the generation counter, incremented on every theme switch.
    fn theme_generation(&self) -> u64;

    /// Returns the in-flight cross-fade, if one has been started.
    fn theme_crossfade(&self) -> Option<&ThemeCrossfade>;

    /// Samples the current cross-fade opacity (0 to 1), or 1 when idle.
    fn theme_crossfade_opacity(&self) -> f32;

    /// Installs `theme` and starts a cross-fade.
    fn set_theme(&mut self, theme: Theme);
}

impl ThemeContextExt for App {
    fn theme(&self) -> &Theme {
        self.try_global::<ThemeState>()
            .map(|state| &state.theme)
            .unwrap_or_else(|| default_theme())
    }

    fn metrics(&self) -> &Metrics {
        self.try_global::<ThemeState>()
            .map(|state| &state.theme.metrics)
            .unwrap_or_else(|| &default_theme().metrics)
    }

    fn theme_state(&self) -> Option<&ThemeState> {
        self.try_global::<ThemeState>()
    }

    fn theme_generation(&self) -> u64 {
        self.theme_state()
            .map(|state| state.generation)
            .unwrap_or(0)
    }

    fn theme_crossfade(&self) -> Option<&ThemeCrossfade> {
        self.theme_state()
            .and_then(|state| state.crossfade.as_ref())
    }

    fn theme_crossfade_opacity(&self) -> f32 {
        self.theme_crossfade()
            .map(|crossfade| crossfade.opacity_with(self))
            .unwrap_or(1.0)
    }

    fn set_theme(&mut self, theme: Theme) {
        set_theme(theme, self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_and_dark_themes_have_distinct_tokens() {
        let light = Theme::light();
        let dark = Theme::dark();

        assert_eq!(light.name, LIGHT_THEME);
        assert_eq!(dark.name, DARK_THEME);
        assert!(!light.is_dark);
        assert!(dark.is_dark);
        assert_ne!(light.background, dark.background);
        assert_ne!(light.surface, dark.surface);
        assert_ne!(light.text_primary, dark.text_primary);
        assert_ne!(light.accent, dark.accent);
        assert_eq!(light.metrics, dark.metrics);
        assert_eq!(Theme::by_name("light"), Some(light.clone()));
        assert_eq!(Theme::by_name("dark"), Some(dark));
        assert_eq!(Theme::by_name("unknown"), None);
    }

    #[test]
    fn theme_overrides_only_replace_set_tokens() {
        let base = Theme::light();
        let accent = gpui::rgb(0x123456).into();
        let mut overrides = ThemeOverrides::new();
        overrides.accent = Some(accent);
        overrides.text_primary = Some(gpui::rgb(0x010203).into());

        let merged = overrides.apply_to(&base);

        assert_eq!(merged.accent, accent);
        assert_eq!(merged.text_primary, gpui::rgb(0x010203).into());
        assert_eq!(merged.background, base.background);
        assert_eq!(merged.surface, base.surface);
        assert_eq!(merged.border, base.border);
        assert_eq!(merged.destructive, base.destructive);
        assert_eq!(merged.metrics, base.metrics);
        assert_eq!(merged.name, base.name);

        let metrics = Metrics {
            spacing_4: 20.0,
            ..Metrics::default()
        };
        let with_metrics = ThemeOverrides {
            metrics: Some(metrics.clone()),
            ..ThemeOverrides::default()
        }
        .merge(&base);
        assert_eq!(with_metrics.metrics, metrics);
        assert_eq!(with_metrics.accent, base.accent);
    }

    #[test]
    fn globals_return_active_theme_and_metrics() {
        let cx = gpui::TestAppContext::single();
        cx.update(|cx| {
            Theme::dark().register(cx);
            assert_eq!(cx.theme(), &Theme::dark());
            assert_eq!(cx.metrics(), &Theme::dark().metrics);
            assert_eq!(cx.theme_generation(), 0);
            assert_eq!(cx.theme_crossfade_opacity(), 1.0);
        });
    }

    #[test]
    fn set_theme_switches_globals_and_starts_crossfade() {
        let cx = gpui::TestAppContext::single();
        cx.update(|cx| {
            Theme::light().register(cx);
            let generation = cx.theme_generation();

            cx.set_theme(Theme::dark());

            assert_eq!(cx.theme(), &Theme::dark());
            assert_eq!(cx.metrics(), &Theme::dark().metrics);
            assert_eq!(cx.theme_generation(), generation + 1);

            let crossfade = cx.theme_crossfade().expect("cross-fade should be recorded");
            assert_eq!(crossfade.generation, generation + 1);
            assert_eq!(crossfade.from, Theme::light());
            assert!(cx.theme_crossfade_opacity() >= 0.0);
            assert!(cx.theme_crossfade_opacity() <= 1.0);
        });
    }

    #[test]
    fn installed_crossfade_driver_overrides_opacity() {
        let cx = gpui::TestAppContext::single();
        cx.update(|cx| {
            set_crossfade_driver(|_, _| 0.5);
            Theme::light().register(cx);
            cx.set_theme(Theme::dark());
            assert_eq!(cx.theme_crossfade_opacity(), 0.5);
            clear_crossfade_driver();
        });
    }
}
