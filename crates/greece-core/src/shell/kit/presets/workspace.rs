//! The full workspace: nav, resizable side panels, footing and floating.

use crate::shell::ShellId;
use crate::shell::kit::ShellSpec;
use crate::shell::kit::modules::{Content, Floating, FootingBar, Nav, Sides, TitleBar};

/// What [`WorkspaceShell`](crate::shell::WorkspaceShell) is built from.
pub fn workspace() -> ShellSpec {
    ShellSpec::new(ShellId::DEFAULT)
        .title_bar(TitleBar::integrated())
        .nav(Nav::from_metadata())
        .sides(Sides::adaptive())
        .content(Content::new().scroll(true))
        .footing(FootingBar::bar().panel_toggles(true))
        .floating(Floating::new())
}
