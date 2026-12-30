//! Theme, localization, and accessible UI primitives for Greece applications.
//!
//! This crate intentionally does not depend on `greece-core`.

pub mod a11y;
pub mod components;
pub mod i18n;
#[cfg(feature = "test-support")]
pub mod testing;
pub mod theme;

pub use a11y::{
    A11yList, A11yListItemExt, ListA11y, compound_accessibility_id, compound_id, focus_or_fallback,
    list_container, list_item,
};
pub use components::{
    Button, ButtonVariant, Checkbox, ControlState, FocusTrap, Icon, IconSource, Image, Input,
    Label, Separator, Spinner, StateStyle, Switch, TextInput, Tooltip, button, checkbox, icon,
    image, label, separator, spinner, switch, text_input, tooltip,
};
pub use i18n::{I18n, I18nError};
#[cfg(feature = "test-support")]
pub use testing::{A11yTree, A11yTreeSource, a11y_tree, a11y_tree_for_element, accessibility_tree};
pub use theme::{
    Metrics, Theme, ThemeContextExt, ThemeCrossfade, ThemeOverrides, ThemeState,
    clear_crossfade_driver, set_crossfade_driver, set_theme,
};
