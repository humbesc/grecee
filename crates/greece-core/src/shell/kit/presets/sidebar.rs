//! Navigation, content and a footing.

use crate::shell::kit::ShellSpec;
use crate::shell::kit::modules::{Content, FootingBar, Nav};

/// The nav on the left, scrolling content, and the footing row.
pub fn sidebar() -> ShellSpec {
    ShellSpec::new("Sidebar")
        .nav(Nav::from_metadata())
        .content(Content::new().scroll(true))
        .footing(FootingBar::bar().panel_toggles(false))
}
