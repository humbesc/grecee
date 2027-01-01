//! The title bar module: window chrome options and custom content.

use crate::app::TitleBarContent;
use crate::shell::TitleBarOptions;

/// Title bar options and the custom content drawn inside the title bar.
///
/// The title bar itself is drawn by the app root above the shell. This module
/// only says how.
#[derive(Clone, Default)]
pub struct TitleBar {
    options: TitleBarOptions,
    content: TitleBarContent,
}

impl TitleBar {
    /// The standard visible title bar.
    pub fn integrated() -> Self {
        Self::default()
    }

    /// No title bar at all. The shell draws its own window chrome.
    pub fn hidden() -> Self {
        Self::from_options(TitleBarOptions::hidden())
    }

    /// Only the window controls, at the top-right corner.
    pub fn controls_only() -> Self {
        Self::from_options(TitleBarOptions::controls_only())
    }

    /// A title bar with explicit `options`.
    pub fn from_options(options: TitleBarOptions) -> Self {
        Self {
            options,
            content: TitleBarContent::default(),
        }
    }

    /// Sets the custom left, center and right content.
    pub fn content(mut self, content: TitleBarContent) -> Self {
        self.content = content;
        self
    }

    /// Replaces the options.
    pub fn set_options(&mut self, options: TitleBarOptions) {
        self.options = options;
    }

    /// Replaces the custom content.
    pub fn set_content(&mut self, content: TitleBarContent) {
        self.content = content;
    }

    /// Options drawn above the shell.
    pub fn options(&self) -> TitleBarOptions {
        self.options
    }

    /// Custom content drawn inside the title bar.
    pub fn title_content(&self) -> TitleBarContent {
        self.content.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_map_to_options() {
        assert_eq!(TitleBar::integrated().options(), TitleBarOptions::default());
        assert!(TitleBar::hidden().options().hide);
        let controls = TitleBar::controls_only().options();
        assert!(controls.hide && controls.controls_only);
    }
}
