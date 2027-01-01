//! Theme, localization, and accessible UI primitives for Greece applications.
//!
//! This crate intentionally does not depend on `greece-core`.

pub mod a11y;
pub mod components;
pub mod i18n;
pub mod layout;
pub mod motion;
#[cfg(feature = "test-support")]
pub mod testing;
pub mod theme;

pub use a11y::{
    A11yList, A11yListItemExt, ListA11y, compound_accessibility_id, compound_id, focus_or_fallback,
    list_container, list_item,
};
pub use components::{
    Button, ButtonVariant, Checkbox, Container, ControlState, FocusTrap, Icon, IconButton,
    IconSource, Image, Input, Label, NavBar, NavBarGroup, NavBarItem, Separator, Spinner,
    StateStyle, Switch, TextInput, Tooltip, button, checkbox, icon, icon_button, image, label,
    nav_bar, separator, spinner, switch, text_input, tooltip,
};
pub use gpui::{Refineable, StyleRefinement, Styled};
pub use i18n::{I18n, I18nError};
#[cfg(feature = "test-support")]
pub use testing::{A11yTree, A11yTreeSource, a11y_tree, a11y_tree_for_element, accessibility_tree};
pub use theme::{
    Metrics, Theme, ThemeContextExt, ThemeCrossfade, ThemeOverrides, ThemeState,
    clear_crossfade_driver, set_crossfade_driver, set_theme,
};
