//! Shell identity and window chrome descriptors.

use gpui::{Pixels, px};
use std::borrow::Cow;
use std::fmt;

/// Stable identity of a shell.
///
/// Shell names come from `#[route(shell = "Name")]` and from shell
/// registrations. The default shell is `"Workspace"`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ShellId {
    name: Cow<'static, str>,
}

impl ShellId {
    /// The default workspace shell identifier.
    pub const DEFAULT: Self = Self::from_static("Workspace");

    /// Creates a shell identifier from a name.
    pub fn from_name(name: &str) -> Self {
        Self {
            name: Cow::Owned(name.to_owned()),
        }
    }

    /// Creates a shell identifier from a static name without allocating.
    pub const fn from_static(name: &'static str) -> Self {
        Self {
            name: Cow::Borrowed(name),
        }
    }

    /// Returns the shell name.
    pub fn name(&self) -> &str {
        self.name.as_ref()
    }

    /// Returns the shell name.
    pub fn as_str(&self) -> &str {
        self.name.as_ref()
    }
}

impl Default for ShellId {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl fmt::Debug for ShellId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ShellId").field(&self.name).finish()
    }
}

impl fmt::Display for ShellId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl From<&str> for ShellId {
    fn from(name: &str) -> Self {
        Self::from_name(name)
    }
}

impl From<String> for ShellId {
    fn from(name: String) -> Self {
        Self {
            name: Cow::Owned(name),
        }
    }
}

/// Options for the window title bar above a shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleBarOptions {
    /// Hide the standard title bar entirely.
    pub hide: bool,
    /// Draw window controls inside the shell's own chrome.
    pub integrated_controls: bool,
    /// Custom title bar height, or the platform default when `None`.
    ///
    /// Greece uses this for its compact client-drawn title bar on platforms
    /// where GPUI falls back to client-side decorations. Server-side native
    /// decorations use the platform's own metrics.
    pub height: Option<Pixels>,
    /// Show only the window controls at the top-right corner.
    ///
    /// When true, no title bar, title text, or drag region is drawn. The
    /// minimize, maximize, and close controls remain available according to
    /// the platform's [`gpui::WindowControls`] capabilities, for both client and
    /// server decorations.
    pub controls_only: bool,
}

impl Default for TitleBarOptions {
    fn default() -> Self {
        Self {
            hide: false,
            integrated_controls: false,
            height: None,
            controls_only: false,
        }
    }
}

impl TitleBarOptions {
    /// Standard visible title bar.
    pub fn new() -> Self {
        Self::default()
    }

    /// Title bar that hides standard chrome.
    pub fn hidden() -> Self {
        Self {
            hide: true,
            ..Self::default()
        }
    }

    /// Window controls at the top-right without a title bar or drag region.
    ///
    /// This hides the standard title bar while keeping the minimize,
    /// maximize, and close controls available. Use [`Self::hidden`] instead
    /// when a custom shell draws its own window chrome.
    pub fn controls_only() -> Self {
        Self {
            hide: true,
            controls_only: true,
            ..Self::default()
        }
    }

    /// Sets a custom title bar height.
    pub fn with_height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }
}

/// The reserved band at the bottom of a shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footing {
    /// Height of the footing in window coordinates.
    pub height: Pixels,
    /// Bottom safe inset contributed to content laid out above the footing.
    pub safe_inset: Pixels,
}

impl Default for Footing {
    fn default() -> Self {
        Self::zero()
    }
}

impl Footing {
    /// No footing and no safe inset.
    pub const fn zero() -> Self {
        Self {
            height: px(0.0),
            safe_inset: px(0.0),
        }
    }

    /// Creates a footing from its height and safe inset contribution.
    pub const fn new(height: Pixels, safe_inset: Pixels) -> Self {
        Self { height, safe_inset }
    }
}
