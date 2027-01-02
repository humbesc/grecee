//! Theme, localization, and accessible UI primitives for Greece applications.
//!
//! This crate intentionally does not depend on `greece-core`.

// Lets `#[derive(Block)]` name `::greece_ui::..` inside this crate.
extern crate self as greece_ui;

pub mod a11y;
pub mod blocks;
pub mod components;
pub mod i18n;
pub(crate) mod interactive;
pub mod layout;
pub mod motion;
pub mod msg;
pub mod surface;
#[cfg(feature = "test-support")]
pub mod testing;
pub mod theme;
pub mod ui_memory;

pub use a11y::{
    A11yList, A11yListItemExt, ListA11y, compound_accessibility_id, compound_id, focus_or_fallback,
    list_container, list_item,
};
pub use components::*;
pub use gpui::{Refineable, StyleRefinement, Styled};
pub use greece_macros::Block;
pub use i18n::{I18n, I18nError};
pub use msg::{Msg, MsgArgs};
#[cfg(feature = "test-support")]
pub use testing::{
    A11yTree, A11yTreeSource, a11y_lint, a11y_tree, a11y_tree_for_element, accessibility_tree,
};
pub use theme::{
    Layers, Metrics, Rounding, RowSize, Theme, ThemeContextExt, ThemeCrossfade, ThemeOverrides,
    ThemeState, clear_crossfade_driver, set_crossfade_driver, set_theme,
};
