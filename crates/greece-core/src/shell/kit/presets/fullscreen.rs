//! Content only, with just the window controls.

use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};

use crate::shell::ShellId;
use crate::shell::kit::modules::TitleBar;
use crate::shell::kit::{Parts, ShellSpec};

/// Places the content so it fills the window.
pub fn fullscreen_frame(parts: &mut Parts) -> AnyElement {
    div().size_full().child(parts.content()).into_any_element()
}

/// A single full-window content region with no surrounding chrome.
pub fn fullscreen() -> ShellSpec {
    ShellSpec::new(ShellId::from_static("Fullscreen"))
        .title_bar(TitleBar::controls_only())
        .compose(|parts, _cx| fullscreen_frame(parts))
}
