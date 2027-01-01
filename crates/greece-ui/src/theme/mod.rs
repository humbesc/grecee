//! Theme and metrics globals.
//!
//! `Theme` holds color tokens, window state and `Metrics` (spacing, radius,
//! row-height, and typography scales). The tokens are declared once in
//! [`tokens`]; layer tunables are in [`layers`] and metrics in [`metrics`].
//! Both are exposed through the [`ThemeState`] GPUI global via
//! [`ThemeContextExt`]. Runtime switching through [`set_theme`] bumps a
//! generation counter and records a cross-fade that callers can sample with
//! [`ThemeContextExt::theme_crossfade_opacity`]. The opacity curve uses the
//! motion primitives of [`crate::motion`].

mod layers;
mod metrics;
mod motion;
mod overrides;
mod tokens;

use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use gpui::{App, Global};

pub use layers::Layers;
pub use motion::{Effects, Ease, Intent, LoopShape, LoopSpec, Motion, MotionTheme, SpringSpec};
pub use metrics::{MAX_SCALE, MIN_SCALE, Metrics, MotionDurations, Rounding, RowSize};
pub use tokens::{DARK_THEME, LIGHT_THEME, Theme, ThemeOverrides};

/// Default duration of the theme cross-fade.
pub const DEFAULT_CROSSFADE_DURATION: Duration = Duration::from_millis(180);

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

impl Theme {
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

    /// Samples the cross-fade through the motion system.
    ///
    /// Uses [`crate::motion::crossfade_opacity`] unless a driver was
    /// installed with [`set_crossfade_driver`], so reduced motion lands on
    /// the end state at once. The result is clamped to `0.0..=1.0`.
    pub fn opacity_with(&self, cx: &App) -> f32 {
        let opacity = match crossfade_driver() {
            Some(driver) => driver(cx, self),
            None => crate::motion::crossfade_opacity(cx, self.started_at.elapsed(), self.duration),
        };
        if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            self.opacity()
        }
    }
}

/// Computes cross-fade opacity from the active motion settings.
///
/// Installing a driver is optional: without one the opacity comes from
/// [`crate::motion::crossfade_opacity`]. A driver receives the cross-fade snapshot and returns an opacity in
/// `0.0..=1.0`; a non-finite result falls back to
/// [`ThemeCrossfade::opacity`].
pub type CrossfadeDriver = dyn Fn(&App, &ThemeCrossfade) -> f32 + Send + Sync + 'static;

static CROSSFADE_DRIVER: RwLock<Option<Arc<CrossfadeDriver>>> = RwLock::new(None);

/// Installs the process-wide cross-fade driver.
///
/// Replaces the default motion-backed curve. Installing a new driver replaces
/// the previous one.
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

    /// Whether frosted surfaces are painted. The one way to read `Theme::blur`.
    fn blurring(&self) -> bool {
        self.theme().blur
    }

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
    fn window_state_defaults_and_overrides() {
        let base = Theme::dark();
        assert_eq!(
            (base.opacity, base.transparent, base.blur),
            (1.0, false, true)
        );
        assert_eq!(base.tint, None);
        let tint = gpui::rgb(0x336699).into();
        let overrides = ThemeOverrides {
            opacity: Some(0.5),
            blur: Some(false),
            tint: Some(Some(tint)),
            ..ThemeOverrides::default()
        };
        let merged = overrides.apply_to(&base);
        assert_eq!(
            (merged.opacity, merged.blur, merged.tint),
            (0.5, false, Some(tint))
        );
        let cleared = ThemeOverrides {
            tint: Some(None),
            ..ThemeOverrides::default()
        }
        .apply_to(&merged);
        assert_eq!(cleared.tint, None);
    }

    #[test]
    fn tokens_lists_every_color_once() {
        let tokens = Theme::dark().tokens();
        let mut names: Vec<_> = tokens.iter().map(|(name, _)| *name).collect();
        assert!(names.contains(&"scrollbar_thumb") && names.contains(&"background"));
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }

    #[test]
    fn new_layer_tokens_differ_between_themes() {
        let (light, dark) = (Theme::light(), Theme::dark());
        assert_ne!(light.control, dark.control);
        assert_ne!(light.popover, dark.popover);
        assert_ne!(light.scrim, dark.scrim);
        assert_ne!(light.scrollbar_thumb, dark.scrollbar_thumb);
        assert_ne!(light.shadow, dark.shadow);
        assert_eq!(light.layers, dark.layers);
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
