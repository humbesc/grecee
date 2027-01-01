//! Construction helpers for [`ThemeOverrides`], which is generated in [`super::tokens`].

use super::{Theme, ThemeOverrides};

impl ThemeOverrides {
    /// Creates an empty override set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Alias for [`ThemeOverrides::apply_to`].
    pub fn merge(&self, base: &Theme) -> Theme {
        self.apply_to(base)
    }
}
