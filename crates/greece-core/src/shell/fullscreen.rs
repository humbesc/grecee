//! The single-region fullscreen shell.

use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};

use super::ShellId;
use super::kit::modules::TitleBar;
use super::kit::{Parts, ShellCx, ShellHost, ShellLayout, ShellSpec};

/// Lays out the content and nothing else, so the content fills the window.
#[derive(Default)]
pub struct FullscreenLayout;

impl ShellLayout for FullscreenLayout {
    fn compose(&mut self, parts: &mut Parts, _cx: &mut ShellCx) -> AnyElement {
        div().size_full().child(parts.content()).into_any_element()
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
        ShellSpec::new(ShellId::from_static("Fullscreen"))
            .title_bar(TitleBar::controls_only())
            .build_with(FullscreenLayout)
    }

    /// Sets the initial content view.
    pub fn content(self, content: impl Into<gpui::AnyView>) -> Self {
        self.with_content(content)
    }

    /// Sets breakpoints used to classify the full-window content area.
    pub fn breakpoints(self, breakpoints: crate::room::Breakpoints) -> Self {
        self.with_breakpoints(breakpoints)
    }
}

impl Default for FullscreenShell {
    fn default() -> Self {
        Self::new()
    }
}
