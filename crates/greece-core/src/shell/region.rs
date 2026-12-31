//! Region slots, responsive behaviors, and resolved shell geometry.

use crate::room::{AppWidth, Room};
use gpui::{Axis, CursorStyle, Edges, Pixels, px};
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

    /// The edge a region exposes for resizing.
    ///
    /// Center and Floating return `None` because they do not have an inline
    /// resize edge.
    pub const fn resize_edge(self) -> Option<RegionEdge> {
        match self {
            Region::Left => Some(RegionEdge::Left),
            Region::Right => Some(RegionEdge::Right),
            Region::Top => Some(RegionEdge::Top),
            Region::Bottom => Some(RegionEdge::Bottom),
            Region::Center | Region::Floating => None,
        }
    }

    /// Alias for [`Region::resize_edge`].
    pub const fn edge(self) -> Option<RegionEdge> {
        self.resize_edge()
    }

    /// The axis a region resizes along, or `None` for Center and Floating.
    pub const fn resize_axis(self) -> Option<Axis> {
        match self {
            Region::Left | Region::Right => Some(Axis::Horizontal),
            Region::Top | Region::Bottom => Some(Axis::Vertical),
            Region::Center | Region::Floating => None,
        }
    }

    /// The cursor shown while resizing this region.
    pub fn resize_cursor(self) -> Option<CursorStyle> {
        self.resize_edge().map(RegionEdge::resize_cursor)
    }

    /// Returns the size produced by dragging this region's edge by `delta`.
    ///
    /// Left and Top grow with positive pointer deltas; Right and Bottom grow
    /// with negative pointer deltas. Center and Floating return `None`.
    pub fn resized_size_for_drag(self, start_size: Pixels, delta: Pixels) -> Option<Pixels> {
        self.resize_edge()
            .map(|edge| edge.resized_size_for_drag(start_size, delta))
    }

    /// Alias for [`Region::resized_size_for_drag`].
    pub fn resize_size_for_drag(self, start_size: Pixels, delta: Pixels) -> Option<Pixels> {
        self.resized_size_for_drag(start_size, delta)
    }
}

/// The resizable edge of a [`Region`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegionEdge {
    Left,
    Right,
    Top,
    Bottom,
}

impl RegionEdge {
    /// Every resize edge, in declaration order.
    pub const ALL: [RegionEdge; 4] = [
        RegionEdge::Left,
        RegionEdge::Right,
        RegionEdge::Top,
        RegionEdge::Bottom,
    ];

    /// The region this edge belongs to.
    pub const fn region(self) -> Region {
        match self {
            RegionEdge::Left => Region::Left,
            RegionEdge::Right => Region::Right,
            RegionEdge::Top => Region::Top,
            RegionEdge::Bottom => Region::Bottom,
        }
    }

    /// The axis this edge moves along.
    pub const fn axis(self) -> Axis {
        match self {
            RegionEdge::Left | RegionEdge::Right => Axis::Horizontal,
            RegionEdge::Top | RegionEdge::Bottom => Axis::Vertical,
        }
    }

    /// True when this edge changes inline width.
    pub const fn is_horizontal(self) -> bool {
        matches!(self.axis(), Axis::Horizontal)
    }

    /// True when this edge changes inline height.
    pub const fn is_vertical(self) -> bool {
        matches!(self.axis(), Axis::Vertical)
    }

    /// The cursor shown while dragging this edge.
    pub fn resize_cursor(self) -> CursorStyle {
        match self.axis() {
            Axis::Horizontal => CursorStyle::ResizeLeftRight,
            Axis::Vertical => CursorStyle::ResizeUpDown,
        }
    }

    /// Returns the size produced by dragging this edge by `delta`.
    pub fn resized_size_for_drag(self, start_size: Pixels, delta: Pixels) -> Pixels {
        match self {
            RegionEdge::Left | RegionEdge::Top => start_size + delta,
            RegionEdge::Right | RegionEdge::Bottom => start_size - delta,
        }
    }

    /// Alias for [`RegionEdge::resized_size_for_drag`].
    pub fn resize_size_for_drag(self, start_size: Pixels, delta: Pixels) -> Pixels {
        self.resized_size_for_drag(start_size, delta)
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

    /// True when at least one behavior has been declared for `region`.
    pub fn declares(&self, region: Region) -> bool {
        self.entries.keys().any(|(entry, _)| *entry == region)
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
    /// Width class of the full application viewport.
    pub app_width: AppWidth,
    /// Content-area room computed from `content_width`.
    pub room: Room,
    /// Width left for the content area after inline panels.
    pub content_width: Pixels,
    /// Space reserved by active panels.
    pub safe_insets: Edges<Pixels>,
    /// Geometry for each registered region.
    pub regions: Vec<RegionGeometry>,
}
