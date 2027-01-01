//! Capability traits a module implements when it supports the operation.
//!
//! A module that does not support one simply does not implement it, so the
//! host never calls a method that would silently do nothing.

use crate::bar::BarContent;
use crate::shell::RegionOverrides;
use gpui::{AnyElement, App, Edges, Pixels, Window};

use super::frame::Frame;

/// Takes part in geometry: how much space does this module claim?
pub trait Measured {
    /// Space claimed on each edge of the content area.
    fn insets(&self, frame: &Frame) -> Edges<Pixels>;
}

/// Has per-frame state (springs, hover, measured sizes).
pub trait Animated {
    /// Advances state by `frame.dt`.
    fn update(&mut self, frame: &Frame, cx: &App);
    /// True while the module still moves and needs another frame.
    fn pending(&self) -> bool;
}

/// What the active screen hands to the shell.
#[derive(Default)]
pub struct ScreenParts {
    /// Region overrides, when the screen has them.
    pub regions: Option<RegionOverrides>,
    /// Footing content, when the screen has it.
    pub footing: Option<BarContent>,
}

/// Reacts to the active screen (region overrides, footing content).
pub trait ScreenAware {
    /// Applies the parts this module understands and ignores the rest.
    fn apply_screen(&mut self, screen: ScreenParts, cx: &mut App);
}

/// Produces an element the layout can place.
pub trait Rendered {
    /// Draws the module for this frame, or `None` when it shows nothing.
    fn render(&mut self, frame: &Frame, window: &mut Window, cx: &mut App)
    -> Option<AnyElement>;
}
