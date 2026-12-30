//! Region slots, responsive behaviors, and resolved shell geometry.

use crate::room::Room;
use gpui::{Edges, Pixels, px};
use std::collections::HashMap;

/// A named slot in a shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Region {
    Left,
    Right,
    Top,
    Bottom,
    Center,
    Floating,
}

impl Region {
    /// Every region, in declaration order.
    pub const ALL: [Region; 6] = [
        Region::Left,
        Region::Right,
        Region::Top,
        Region::Bottom,
        Region::Center,
        Region::Floating,
    ];

    /// True for regions that consume horizontal space beside the content.
    pub const fn is_horizontal(self) -> bool {
        matches!(self, Region::Left | Region::Right)
    }

    /// True for regions that consume vertical space above or below content.
    pub const fn is_vertical(self) -> bool {
        matches!(self, Region::Top | Region::Bottom)
    }
}

/// How a region participates in layout at a given [`Room`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RegionBehavior {
    /// Inline at the region's full declared size.
    Visible,
    /// Inline at the given reduced size.
    Collapsed(Pixels),
    /// Floating above content with no layout contribution.
    Overlay,
    /// Removed from the layout tree.
    Hidden,
}

impl RegionBehavior {
    /// The inline layout width contributed by this behavior.
    ///
    /// `Visible` returns the declared width, `Collapsed` its configured width,
    /// `Overlay` returns zero, and `Hidden` returns `None` because the region
    /// is absent from the layout tree.
    pub fn layout_width(self, declared: Pixels) -> Option<Pixels> {
        match self {
            RegionBehavior::Visible => Some(declared),
            RegionBehavior::Collapsed(width) => Some(width),
            RegionBehavior::Overlay => Some(px(0.0)),
            RegionBehavior::Hidden => None,
        }
    }

    /// True when the region floats instead of taking layout space.
    pub const fn is_overlay(self) -> bool {
        matches!(self, RegionBehavior::Overlay)
    }

    /// True when the region is absent.
    pub const fn is_hidden(self) -> bool {
        matches!(self, RegionBehavior::Hidden)
    }
}

/// Sparse map from `(Region, Room)` to [`RegionBehavior`].
#[derive(Clone, Debug, Default)]
pub struct BehaviorMap {
    entries: HashMap<(Region, Room), RegionBehavior>,
}

impl BehaviorMap {
    /// Creates an empty map. Missing entries fall back to
    /// [`RegionBehavior::Visible`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares the behavior for `region` at `room`.
    pub fn at(mut self, region: Region, room: Room, behavior: RegionBehavior) -> Self {
        self.set(region, room, behavior);
        self
    }

    /// Declares the behavior for `region` at `room`.
    pub fn set(&mut self, region: Region, room: Room, behavior: RegionBehavior) {
        self.entries.insert((region, room), behavior);
    }

    /// Looks up the behavior for `region` at `room`.
    ///
    /// Returns [`RegionBehavior::Visible`] when the pair is undeclared.
    pub fn get(&self, region: Region, room: Room) -> RegionBehavior {
        self.entries
            .get(&(region, room))
            .copied()
            .unwrap_or(RegionBehavior::Visible)
    }

    /// Returns the inline layout width for `region` at `room`.
    pub fn layout_width(&self, region: Region, room: Room, declared: Pixels) -> Option<Pixels> {
        self.get(region, room).layout_width(declared)
    }

    /// True when no behaviors have been declared.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
/// Resolved geometry for one region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionGeometry {
    /// The region this geometry belongs to.
    pub region: Region,
    /// Behavior used to resolve the region.
    pub behavior: RegionBehavior,
    /// Current inline size in the layout. Overlays and hidden regions use 0.
    pub inline_size: Pixels,
}

/// Resolved shell geometry for a viewport.
#[derive(Clone, Debug, PartialEq)]
pub struct ShellGeometry {
    /// Content-area room computed from `content_width`.
    pub room: Room,
    /// Width left for the content area after inline panels.
    pub content_width: Pixels,
    /// Space reserved by active panels.
    pub safe_insets: Edges<Pixels>,
    /// Geometry for each registered region.
    pub regions: Vec<RegionGeometry>,
}
