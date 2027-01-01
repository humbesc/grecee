//! The single-region fullscreen shell.

use gpui::AnyElement;

use super::kit::presets::{fullscreen, fullscreen_frame};
use super::kit::{Parts, ShellCx, ShellHost, ShellLayout};

/// Lays out the content and nothing else, so the content fills the window.
#[derive(Default)]
pub struct FullscreenLayout;

impl ShellLayout for FullscreenLayout {
    const REGIONS: bool = false;
    const FOOTING: bool = false;

    fn compose(&mut self, parts: &mut Parts, _cx: &mut ShellCx) -> AnyElement {
        fullscreen_frame(parts)
    }
}

/// A single full-window content region with no surrounding chrome.
///
/// The title bar is hidden, but minimize, maximize, and close controls remain
/// available at the top-right corner for both client and server decorations.
pub type FullscreenShell = ShellHost<FullscreenLayout>;

impl FullscreenShell {
    /// Creates an empty fullscreen shell.
    pub fn new() -> Self {
        fullscreen().build_with(FullscreenLayout)
    }
}

impl Default for FullscreenShell {
    fn default() -> Self {
        Self::new()
    }
}
