//! Content with one resizable side panel and a footing.

use crate::shell::kit::ShellSpec;
use crate::shell::kit::modules::{Content, FootingBar, Sides};

/// Content with adaptive, resizable side panels and a footing with toggles.
pub fn split() -> ShellSpec {
    ShellSpec::new("Split")
        .sides(Sides::adaptive())
        .content(Content::new().scroll(true))
        .footing(FootingBar::bar().panel_toggles(true))
}
