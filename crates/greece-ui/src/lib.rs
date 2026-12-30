//! Theme, localization, and accessible UI primitives for Greece applications.
//!
//! This crate intentionally does not depend on `greece-core`.

pub mod i18n;
pub mod theme;

pub use i18n::{I18n, I18nError};
pub use theme::{
    Metrics, Theme, ThemeContextExt, ThemeCrossfade, ThemeOverrides, ThemeState, set_theme,
};
