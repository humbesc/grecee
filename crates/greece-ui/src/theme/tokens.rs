//! The one table that declares every color token.
//!
//! Responsibility: generate [`Theme`], [`ThemeOverrides`] and the built-in
//! light and dark palettes from a single list. Adding a token is one row in
//! the `colors` block. A row without both a `light` and a `dark` value does
//! not compile, so no token ships for one theme only.
//!
//! `Theme` and `ThemeOverrides` are generated and therefore exempt from the
//! 15-field limit of the SOLID size rule.

use gpui::Hsla;

use super::layers::Layers;
use super::motion::MotionTheme;
use super::metrics::Metrics;

/// Name of the built-in light theme.
pub const LIGHT_THEME: &str = "light";
/// Name of the built-in dark theme.
pub const DARK_THEME: &str = "dark";

/// Opaque color from `0xRRGGBB`.
fn c(hex: u32) -> Hsla {
    gpui::rgb(hex).into()
}

/// Color with alpha from `0xRRGGBBAA`.
fn a(hex: u32) -> Hsla {
    gpui::rgba(hex).into()
}

/// Declares `Theme`, `ThemeOverrides`, and the two built-in palettes.
macro_rules! define_theme {
    (
        extras {
            $( $(#[$emeta:meta])* $efield:ident : $ety:ty = $edefault:expr; )*
        }
        colors {
            $( $(#[$cmeta:meta])* $cname:ident { light: $light:expr, dark: $dark:expr } )*
        }
    ) => {
        /// Color tokens and window state for a Greece theme.
        ///
        /// Components read every color, radius, and spacing value from
        /// `cx.theme()` rather than hardcoding literals.
        #[derive(Clone, Debug, PartialEq)]
        pub struct Theme {
            /// Theme name (`light` or `dark` for the built-ins).
            pub name: String,
            /// Whether this is a dark palette.
            pub is_dark: bool,
            $( $(#[$emeta])* pub $efield: $ety, )*
            $( $(#[$cmeta])* pub $cname: Hsla, )*
        }

        impl Theme {
            /// Every color token as `(name, color)`, in declaration order.
            /// Used by the gallery swatches and the token audit.
            pub fn tokens(&self) -> Vec<(&'static str, Hsla)> {
                vec![ $( (stringify!($cname), self.$cname), )* ]
            }

            fn build(dark: bool) -> Self {
                Self {
                    name: if dark { DARK_THEME } else { LIGHT_THEME }.to_string(),
                    is_dark: dark,
                    $( $efield: $edefault, )*
                    $( $cname: if dark { $dark } else { $light }, )*
                }
            }
        }

        /// A partial theme override.
        ///
        /// Every field is optional. `apply_to` leaves tokens without an
        /// override at their base-theme values, so a user can customize a
        /// single accent color without clobbering the rest of the palette.
        /// For `tint`, `Some(None)` clears the base theme's tint.
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct ThemeOverrides {
            $( $(#[$emeta])* pub $efield: Option<$ety>, )*
            $( $(#[$cmeta])* pub $cname: Option<Hsla>, )*
        }

        impl ThemeOverrides {
            /// Merges the set fields into `base`, leaving every unset field untouched.
            pub fn apply_to(&self, base: &Theme) -> Theme {
                let mut theme = base.clone();
                $( if let Some(value) = &self.$efield { theme.$efield = value.clone(); } )*
                $( if let Some(value) = self.$cname { theme.$cname = value; } )*
                theme
            }
        }
    };
}

define_theme! {
    extras {
        /// Spacing, radii, sizes and typography.
        metrics: Metrics = Metrics::default();
        /// Fill and blur tunables of the translucent layers.
        layers: Layers = Layers::default();
        /// Motion by intent. A sober theme uses curves only.
        motion: MotionTheme = MotionTheme::standard();
        /// What the window keeps of its own fill, 0.2 to 1.0.
        opacity: f32 = 1.0;
        /// The window is see-through.
        transparent: bool = false;
        /// Frosted surfaces are painted. Read it through `blurring()` only.
        blur: bool = true;
        /// Ask the platform to blur the desktop behind a see-through window.
        blur_window: bool = false;
        /// Optional accent wash applied to the background.
        tint: Option<Hsla> = None;
    }
    colors {
        // ---- Base ----
        /// Page background.
        background { light: c(0xF5F5F7), dark: c(0x101013) }
        /// Raised surface (cards, panels).
        surface { light: c(0xFFFFFF), dark: c(0x19191D) }
        /// Surface while hovered.
        surface_hover { light: c(0xEEEEF1), dark: c(0x232329) }
        /// Surface while pressed.
        surface_active { light: c(0xE2E2E7), dark: c(0x2D2D35) }
        /// Hairline border.
        border { light: c(0xD7D7DD), dark: c(0x34343C) }
        /// Border of a focused control.
        border_focused { light: c(0x2F6FEB), dark: c(0x7AA2FF) }
        /// Border of a hovered control.
        border_hover { light: c(0x2F6FEB), dark: c(0x7AA2FF) }
        /// Line drawn along a resize handle at rest.
        resize_handle { light: c(0xD7D7DD), dark: c(0x34343C) }
        /// Fill of a resize handle while hovered or dragged.
        resize_handle_hover { light: c(0x2F6FEB).opacity(0.35), dark: c(0x7AA2FF).opacity(0.35) }
        /// Primary text.
        text_primary { light: c(0x1B1B1F), dark: c(0xF2F2F5) }
        /// Secondary text.
        text_secondary { light: c(0x5D5D66), dark: c(0xA7A7B2) }
        /// Disabled text.
        text_disabled { light: c(0xA0A0A8), dark: c(0x63636D) }
        /// Accent fill.
        accent { light: c(0x2F6FEB), dark: c(0x7AA2FF) }
        /// Accent fill while hovered.
        accent_hover { light: c(0x255FCC), dark: c(0x97B6FF) }
        /// Text on an accent fill.
        accent_foreground { light: c(0xFFFFFF), dark: c(0x101426) }
        /// Destructive fill.
        destructive { light: c(0xD92D20), dark: c(0xFF6B61) }
        /// Text on a destructive fill.
        destructive_foreground { light: c(0xFFFFFF), dark: c(0x240D0A) }
        /// Success fill.
        success { light: c(0x12805C), dark: c(0x57D39C) }
        /// Warning fill.
        warning { light: c(0xB54708), dark: c(0xFDB022) }
        /// Full-window fill behind a modal (older name of `scrim`).
        overlay { light: a(0x00000066), dark: a(0x00000099) }
        /// Focus outline.
        focus_ring { light: c(0x2F6FEB), dark: c(0x7AA2FF) }

        // ---- Layers ----
        /// Translucent tint of a secondary control at rest.
        control { light: a(0x0000000D), dark: a(0xFFFFFF14) }
        /// The control tint while hovered.
        control_hover { light: a(0x00000014), dark: a(0xFFFFFF1F) }
        /// The control tint while pressed.
        control_active { light: a(0x0000001F), dark: a(0xFFFFFF2B) }
        /// Quiet, flat ground for text fields, off switches and segmented tracks.
        control_quiet { light: a(0x0000000F), dark: a(0xFFFFFF0D) }
        /// Base color of floating surfaces (menus, popovers, tooltips, toasts).
        popover { light: c(0xFFFFFF), dark: c(0x1F1F24) }
        /// Text on a popover.
        popover_foreground { light: c(0x1B1B1F), dark: c(0xF2F2F5) }
        /// Full-window fill behind a modal.
        scrim { light: a(0x00000052), dark: a(0x000000A6) }

        // ---- Chrome ----
        /// Client title bar fill.
        title_bar { light: c(0xEDEDF0), dark: c(0x151518) }
        /// Bottom hairline of the title bar.
        title_bar_border { light: c(0xD7D7DD), dark: c(0x2A2A31) }
        /// Fill of the footing row.
        footing { light: c(0xF0F0F3), dark: c(0x141417) }
        /// Nav and side panel fill.
        sidebar { light: c(0xEFEFF2), dark: c(0x141417) }
        /// Fill under the entry of the open page.
        sidebar_accent { light: a(0x2F6FEB1F), dark: a(0x7AA2FF26) }
        /// Separator of the nav and side panels.
        sidebar_border { light: c(0xDDDDE2), dark: c(0x2A2A31) }

        // ---- Interaction ----
        /// Hover fill shared by table rows, cards, list rows and nav entries.
        row_hover { light: a(0x0000000A), dark: a(0xFFFFFF0F) }
        /// Active fill shared by table rows, cards, list rows and nav entries.
        row_active { light: a(0x00000014), dark: a(0xFFFFFF1A) }
        /// Text and item selection fill.
        selection { light: a(0x2F6FEB40), dark: a(0x7AA2FF4D) }
        /// Hover fill of destructive buttons.
        danger_hover { light: c(0xB42318), dark: c(0xFF8A80) }

        // ---- Data ----
        /// Table header fill.
        table_head { light: c(0xF3F3F6), dark: c(0x1E1E23) }
        /// Table header text.
        table_head_foreground { light: c(0x5D5D66), dark: c(0xA7A7B2) }
        /// Hairline between table rows.
        table_row_border { light: c(0xE7E7EC), dark: c(0x2A2A31) }
        /// Border of the active table row.
        table_active_border { light: c(0x2F6FEB), dark: c(0x7AA2FF) }

        // ---- Feedback ----
        /// Error icon drawn on a popover.
        status_error { light: c(0xD92D20), dark: c(0xFF6B61) }
        /// Success icon drawn on a popover.
        status_success { light: c(0x12805C), dark: c(0x57D39C) }
        /// Warning icon drawn on a popover.
        status_warning { light: c(0xB54708), dark: c(0xFDB022) }
        /// Info icon drawn on a popover.
        status_info { light: c(0x2F6FEB), dark: c(0x7AA2FF) }
        /// Filled part of progress bars and sliders.
        progress { light: c(0x2F6FEB), dark: c(0x7AA2FF) }

        // ---- Scroll ----
        /// Scrollbar thumb at rest.
        scrollbar_thumb { light: a(0x00000040), dark: a(0xFFFFFF40) }
        /// Scrollbar thumb while hovered or dragged.
        scrollbar_thumb_hover { light: a(0x00000073), dark: a(0xFFFFFF73) }
        /// Scrollbar track.
        scrollbar_track { light: a(0x0000000A), dark: a(0xFFFFFF0A) }

        // ---- Effects ----
        /// Drop shadow color of floating surfaces.
        shadow { light: a(0x00000029), dark: a(0x00000080) }
    }
}

impl Theme {
    /// Built-in light theme.
    pub fn light() -> Self {
        Self::build(false)
    }

    /// Built-in dark theme.
    pub fn dark() -> Self {
        Self::build(true)
    }
}
