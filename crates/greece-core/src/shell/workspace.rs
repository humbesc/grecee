//! The split-panel workspace shell.

use super::kit::presets::workspace;
use super::kit::{ShellHost, SpecLayout};

/// A split-panel shell with Left, Right, Center and Floating regions, a nav
/// and a footing row at the bottom.
///
/// It is the [`workspace`] preset built on the kit host. Ordinary Left and
/// Right panels use the adaptive [`AppWidth`](crate::room::AppWidth) rules:
/// hidden when Narrow, capped at 200px when Regular, and restored to their
/// last expanded size when Wide or Spacious. Their real resize minimum is
/// 150px; dragging below it hides the panel. The default nav bar is the Left
/// region when no Left panel exists and nav metadata is registered.
pub type WorkspaceShell = ShellHost<SpecLayout>;

impl WorkspaceShell {
    /// Creates an empty workspace shell.
    pub fn new() -> Self {
        workspace().build()
    }
}

impl Default for WorkspaceShell {
    fn default() -> Self {
        Self::new()
    }
}
