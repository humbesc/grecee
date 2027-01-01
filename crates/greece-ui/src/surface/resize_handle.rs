//! The look of a resize handle.
//!
//! Responsibility: hold the colors and thickness shared by every resize
//! handle (the shell's region handles and `SidePanel`'s grip), so they look
//! the same.

use gpui::{Hsla, Pixels, px};

use crate::theme::Theme;

/// Colors and thickness of a resize handle.
///
/// A handle keeps its full hit area but draws only a thin line, like a
/// regular border. Hover does not change the look: only the pointer turns
/// into a resize cursor, so every handle looks the same as a plain edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeHandleStyle {
    /// Color of the line.
    pub line: Hsla,
    /// Thickness of the line.
    pub line_width: Pixels,
}

impl ResizeHandleStyle {
    /// Builds the style from a theme's `resize_handle` and
    /// `metrics.border_width`.
    pub fn from_theme(theme: &Theme) -> Self {
        Self {
            line: theme.resize_handle,
            line_width: px(theme.metrics.border_width),
        }
    }
}
