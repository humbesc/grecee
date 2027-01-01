//! Shared region resize state and drag handles.
//!
//! A [`RegionResizer`] is shell-independent: a shell declares which regions
//! are resizable, optionally configures their bounds, stores user-selected
//! sizes, and asks the resizer for resolved geometry and drag handles.

use super::region::Region;
use gpui::{
    App, AppContext, DragMoveEvent, Empty, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Point, StatefulInteractiveElement, Styled, Window, div, px,
};
use greece_ui::Theme;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Minimum space kept for content between two opposite regions.
///
/// A shell can use this when it turns the space left by an opposite region
/// into a dynamic resize limit, so a pair of panels cannot consume the whole
/// viewport.
pub const MIN_CONTENT_GUTTER: Pixels = px(10.0);

/// Clamps `size` to a nonnegative minimum and optional maximum.
///
/// When `max` is present and smaller than `min`, `min` wins so the result is
/// always a valid size.
pub fn clamp_inline_size(size: Pixels, min: Pixels, max: Option<Pixels>) -> Pixels {
    let min = min.max(px(0.0));
    let size = size.max(px(0.0));
    match max.map(|max| max.max(min)) {
        Some(max) => size.clamp(min, max),
        None => size.max(min),
    }
}

/// Optional resize limits for one region.
///
/// The default is unbounded with a zero minimum, matching an ordinary
/// resizable region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionResize {
    /// Smallest inline size the region can be dragged to.
    pub min_inline_size: Pixels,
    /// Largest inline size the region can be dragged to, or `None` for no
    /// upper bound.
    pub max_inline_size: Option<Pixels>,
}

impl Default for RegionResize {
    fn default() -> Self {
        Self {
            min_inline_size: px(0.0),
            max_inline_size: None,
        }
    }
}

impl RegionResize {
    /// Creates resize limits from a minimum and optional maximum.
    pub fn new(min_inline_size: Pixels, max_inline_size: impl Into<Option<Pixels>>) -> Self {
        Self {
            min_inline_size,
            max_inline_size: max_inline_size.into(),
        }
        .normalized()
    }

    /// Creates an unbounded configuration with a zero minimum.
    pub const fn unbounded() -> Self {
        Self {
            min_inline_size: px(0.0),
            max_inline_size: None,
        }
    }

    /// Sets the minimum inline size.
    pub fn min_inline_size(mut self, min_inline_size: Pixels) -> Self {
        self.min_inline_size = min_inline_size;
        self.normalized()
    }

    /// Sets the maximum inline size. Pass `None` to remove the upper bound.
    pub fn max_inline_size(mut self, max_inline_size: impl Into<Option<Pixels>>) -> Self {
        self.max_inline_size = max_inline_size.into();
        self.normalized()
    }

    /// Alias for [`RegionResize::min_inline_size`].
    #[deprecated(note = "use `min_inline_size`")]
    pub fn with_min_inline_size(self, min_inline_size: Pixels) -> Self {
        self.min_inline_size(min_inline_size)
    }

    /// Alias for [`RegionResize::max_inline_size`].
    #[deprecated(note = "use `max_inline_size`")]
    pub fn with_max_inline_size(self, max_inline_size: impl Into<Option<Pixels>>) -> Self {
        self.max_inline_size(max_inline_size)
    }

    /// Clamps `size` to these limits.
    pub fn clamp(self, size: Pixels) -> Pixels {
        clamp_inline_size(size, self.min_inline_size, self.max_inline_size)
    }

    fn normalized(mut self) -> Self {
        self.min_inline_size = self.min_inline_size.max(px(0.0));
        self.max_inline_size = self
            .max_inline_size
            .map(|max_inline_size| max_inline_size.max(px(0.0)));
        self
    }
}

/// Shell-independent resize configuration, user sizes, geometry, and handles.
///
/// A shell opts regions into resizing with [`RegionResizer::resizable`] and
/// optionally bounds them with [`RegionResizer::region_resize`]. User-selected
/// sizes live in the resizer, so they survive screen/content changes for the
/// lifetime of the shell. A custom [`Shell`](super::Shell) can use the same
/// geometry helpers and [`RegionResizer::resize_handle`] as
/// [`WorkspaceShell`](super::WorkspaceShell).
#[derive(Clone, Debug)]
pub struct RegionResizer {
    resizable: BTreeMap<Region, bool>,
    limits: BTreeMap<Region, RegionResize>,
    sizes: BTreeMap<Region, Pixels>,
    /// Dynamic upper bounds computed by the shell from the space left by
    /// opposite regions. These are separate from the static `limits`.
    available: BTreeMap<Region, Pixels>,
    /// Pointer position when the current drag began. Shared across renders so
    /// a handle rebuilt during the drag reads the same origin.
    drag_origin: Rc<Cell<Point<Pixels>>>,
}

impl Default for RegionResizer {
    fn default() -> Self {
        Self::with_enabled_edges(true)
    }
}

impl RegionResizer {
    /// Thickness of a drag handle in logical pixels.
    pub const HANDLE_SIZE: Pixels = px(5.0);

    /// Creates a resizer with Left and Right enabled.
    ///
    /// Each region defaults to a zero minimum and no maximum. Center and
    /// Floating never receive handles.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a resizer with every region disabled.
    pub fn none() -> Self {
        Self::with_enabled_edges(false)
    }

    /// Creates a resizer enabling only `regions`.
    pub fn for_regions(regions: impl IntoIterator<Item = Region>) -> Self {
        let mut resizer = Self::none();
        for region in regions {
            resizer.set_resizable(region, true);
        }
        resizer
    }

    fn with_enabled_edges(enabled: bool) -> Self {
        let mut resizable = BTreeMap::new();
        for region in Region::ALL {
            resizable.insert(region, enabled && region.resize_edge().is_some());
        }
        Self {
            resizable,
            limits: BTreeMap::new(),
            sizes: BTreeMap::new(),
            available: BTreeMap::new(),
            drag_origin: Rc::new(Cell::new(Point::default())),
        }
    }

    /// Returns the configured handle thickness.
    pub const fn handle_size(&self) -> Pixels {
        Self::HANDLE_SIZE
    }

    /// Enables or disables user resizing for `region`.
    pub fn resizable(mut self, region: Region, resizable: bool) -> Self {
        self.set_resizable(region, resizable);
        self
    }

    /// Alias for [`RegionResizer::resizable`].
    #[deprecated(note = "use `resizable`")]
    pub fn with_resizable(self, region: Region, resizable: bool) -> Self {
        self.resizable(region, resizable)
    }

    /// Enables or disables user resizing for `region` without consuming the
    /// resizer.
    pub fn set_resizable(&mut self, region: Region, resizable: bool) {
        self.resizable
            .insert(region, resizable && region.resize_edge().is_some());
    }

    /// Returns true when `region` can be resized.
    pub fn is_resizable(&self, region: Region) -> bool {
        region.resize_edge().is_some() && self.resizable.get(&region).copied().unwrap_or(false)
    }

    /// Sets optional limits for `region`.
    pub fn region_resize(mut self, region: Region, resize: RegionResize) -> Self {
        self.set_region_resize(region, resize);
        self
    }

    /// Alias for [`RegionResizer::region_resize`].
    #[deprecated(note = "use `region_resize`")]
    pub fn with_region_resize(self, region: Region, resize: RegionResize) -> Self {
        self.region_resize(region, resize)
    }

    /// Sets optional limits for `region` without consuming the resizer.
    pub fn set_region_resize(&mut self, region: Region, resize: RegionResize) {
        self.limits.insert(region, resize.normalized());
    }

    /// Returns the resize limits for `region`.
    pub fn resize_config(&self, region: Region) -> RegionResize {
        self.limits.get(&region).copied().unwrap_or_default()
    }

    /// Alias for [`RegionResizer::resize_config`].
    #[deprecated(note = "use `resize_config`")]
    pub fn region_resize_config(&self, region: Region) -> RegionResize {
        self.resize_config(region)
    }

    /// Sets a dynamic upper bound for `region` from the space currently
    /// available in the shell.
    ///
    /// The limit applies in addition to the configured static maximum; the
    /// smaller of the two wins. It is intended for shells that can measure the
    /// opposite region, so a panel cannot consume the space reserved for
    /// content. Pass a size in the region's inline axis (width for Left/Right).
    pub fn set_available_inline_size(&mut self, region: Region, size: Pixels) {
        self.available.insert(region, size.max(px(0.0)));
    }

    /// Builder form of [`RegionResizer::set_available_inline_size`].
    pub fn with_available_inline_size(mut self, region: Region, size: Pixels) -> Self {
        self.set_available_inline_size(region, size);
        self
    }

    /// Removes the dynamic upper bound for `region`.
    pub fn clear_available_inline_size(&mut self, region: Region) -> Option<Pixels> {
        self.available.remove(&region)
    }

    /// Returns the dynamic upper bound for `region`, if one is set.
    pub fn available_inline_size(&self, region: Region) -> Option<Pixels> {
        self.available.get(&region).copied()
    }

    /// Returns the effective maximum for `region`.
    ///
    /// The configured static maximum and the dynamic available size both act
    /// as upper bounds, so the smaller one wins. Returns `None` when neither
    /// is set.
    pub fn effective_max_inline_size(&self, region: Region) -> Option<Pixels> {
        let static_max = self
            .limits
            .get(&region)
            .and_then(|resize| resize.max_inline_size);
        let available = self.available.get(&region).copied();
        match (static_max, available) {
            (Some(static_max), Some(available)) => Some(static_max.min(available)),
            (Some(static_max), None) => Some(static_max),
            (None, Some(available)) => Some(available),
            (None, None) => None,
        }
    }

    /// Returns `region`'s configured minimum and effective maximum.
    pub fn resolved_resize(&self, region: Region) -> RegionResize {
        RegionResize {
            min_inline_size: self.resize_config(region).min_inline_size,
            max_inline_size: self.effective_max_inline_size(region),
        }
    }

    /// Clamps `size` to `region`'s configured limits.
    ///
    /// Both the static maximum and the dynamic available size apply. The
    /// minimum still wins when the available space is smaller than it.
    pub fn clamp_inline_size(&self, region: Region, size: Pixels) -> Pixels {
        self.resolved_resize(region).clamp(size)
    }

    /// Returns the user-resized inline size for `region`, if one is stored.
    pub fn resized_inline_size(&self, region: Region) -> Option<Pixels> {
        self.sizes.get(&region).copied()
    }

    /// Resolves a region's inline size.
    ///
    /// A stored user size wins over `desired_inline_size`; the result is
    /// clamped to the region's configured limits and dynamic available size.
    pub fn resolved_inline_size(&self, region: Region, desired_inline_size: Pixels) -> Pixels {
        let requested = self
            .sizes
            .get(&region)
            .copied()
            .unwrap_or(desired_inline_size);
        self.clamp_inline_size(region, requested)
    }

    /// Resolves a region's inline size using only its static limits.
    ///
    /// This ignores the dynamic available size. Shells use it to measure the
    /// size an opposite region would occupy before dynamic clamping, which
    /// keeps two opposite regions from feeding each other's limits back and
    /// forth.
    pub fn resolved_inline_size_without_available(
        &self,
        region: Region,
        desired_inline_size: Pixels,
    ) -> Pixels {
        let requested = self
            .sizes
            .get(&region)
            .copied()
            .unwrap_or(desired_inline_size);
        self.resize_config(region).clamp(requested)
    }

    /// Alias for [`RegionResizer::resolved_inline_size`].
    #[deprecated(note = "use `resolved_inline_size`")]
    pub fn inline_size(&self, region: Region, desired_inline_size: Pixels) -> Pixels {
        self.resolved_inline_size(region, desired_inline_size)
    }

    /// Applies a dragged `size` to `region`.
    ///
    /// Returns the stored, clamped size, or `None` when the region is not
    /// resizable.
    pub fn resize_region(&mut self, region: Region, size: Pixels) -> Option<Pixels> {
        if !self.is_resizable(region) {
            return None;
        }
        let size = self.clamp_inline_size(region, size);
        self.sizes.insert(region, size);
        Some(size)
    }

    /// Alias for [`RegionResizer::resize_region`].
    #[deprecated(note = "use `resize_region`")]
    pub fn set_resized_inline_size(&mut self, region: Region, size: Pixels) -> Option<Pixels> {
        self.resize_region(region, size)
    }

    /// Removes the user-selected size for `region`.
    pub fn clear_resized_inline_size(&mut self, region: Region) -> Option<Pixels> {
        self.sizes.remove(&region)
    }

    /// Removes all user-selected sizes while keeping region configuration.
    pub fn clear_resized_sizes(&mut self) {
        self.sizes.clear();
    }

    /// Returns a reusable, unstyled drag handle for `region`.
    ///
    /// The handle is an invisible hit area of [`RegionResizer::HANDLE_SIZE`]:
    /// it draws no line, border or hover fill. Use
    /// [`RegionResizer::resize_handle_with_style`] to draw one.
    ///
    /// The handle reports the new inline size to `on_resize`. It uses
    /// [`Region::resized_size_for_drag`] for edge direction, the matching
    /// resize cursor, and GPUI `on_drag`/`on_drag_move`, so dragging keeps
    /// working after the pointer leaves the handle. Returns `None` when the
    /// region is disabled or is not an edge region.
    pub fn resize_handle(
        &self,
        region: Region,
        start_size: Pixels,
        on_resize: impl Fn(Pixels, &mut Window, &mut App) + 'static,
    ) -> Option<impl IntoElement> {
        self.build_resize_handle(region, start_size, None, on_resize)
    }

    /// Like [`RegionResizer::resize_handle`], but draws `style`: a thin
    /// centered line at rest and a fill over the hit area on hover.
    pub fn resize_handle_with_style(
        &self,
        region: Region,
        start_size: Pixels,
        style: ResizeHandleStyle,
        on_resize: impl Fn(Pixels, &mut Window, &mut App) + 'static,
    ) -> Option<impl IntoElement> {
        self.build_resize_handle(region, start_size, Some(style), on_resize)
    }

    fn build_resize_handle(
        &self,
        region: Region,
        start_size: Pixels,
        style: Option<ResizeHandleStyle>,
        on_resize: impl Fn(Pixels, &mut Window, &mut App) + 'static,
    ) -> Option<impl IntoElement> {
        let edge = region.resize_edge()?;
        if !self.is_resizable(region) {
            return None;
        }

        let origin = self.drag_origin.clone();
        let mouse_down_origin = origin.clone();
        let drag_origin = origin;
        let name = region_name(region);
        let cursor = edge.resize_cursor();

        let mut handle = div()
            .id(format!("greece-region-resize-{name}"))
            .debug_selector(move || format!("greece-region-resize-{name}"))
            .absolute()
            .cursor(cursor)
            .occlude()
            .on_mouse_down(MouseButton::Left, move |event, _, _| {
                mouse_down_origin.set(event.position);
            })
            .on_drag_move(move |event: &DragMoveEvent<RegionResizeDrag>, window, cx| {
                let drag = event.drag(cx);
                if drag.region != region {
                    return;
                }
                let origin = drag.origin.get();
                let pointer = event.event.position;
                let delta = pointer.x - origin.x;
                let Some(size) = region.resized_size_for_drag(drag.start_size, delta) else {
                    return;
                };
                on_resize(size, window, cx);
            })
            .on_drag(
                RegionResizeDrag {
                    region,
                    start_size,
                    origin: drag_origin,
                },
                |_, _, _, cx| cx.new(|_| Empty),
            );

        if let Some(style) = style {
            let (line, hover, line_width) = (style.line, style.hover, style.line_width);
            handle = handle
                .flex()
                .flex_row()
                .justify_center()
                .hover(move |s| s.bg(hover))
                .child(div().w(line_width).h_full().bg(line));
        }
        handle = handle.top_0().bottom_0().w(Self::HANDLE_SIZE);

        // At zero size the outer edge is the only visible/reachable anchor.
        handle = match region {
            Region::Left if start_size <= px(0.0) => handle.left_0(),
            Region::Left => handle.right_0(),
            Region::Right if start_size <= px(0.0) => handle.right_0(),
            Region::Right => handle.left_0(),
            Region::Center | Region::Floating => handle,
        };

        Some(handle)
    }

    /// Alias for [`RegionResizer::resize_handle`].
    #[deprecated(note = "use `resize_handle`")]
    pub fn handle(
        &self,
        region: Region,
        start_size: Pixels,
        on_resize: impl Fn(Pixels, &mut Window, &mut App) + 'static,
    ) -> Option<impl IntoElement> {
        self.resize_handle(region, start_size, on_resize)
    }
}

/// Colors and thickness of a resize handle.
///
/// The handle keeps its full hit area ([`RegionResizer::HANDLE_SIZE`]) but
/// draws only a thin centered line at rest, like a regular border, and fills
/// the hit area with `hover` while hovered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeHandleStyle {
    /// Color of the line drawn at rest.
    pub line: Hsla,
    /// Fill of the hit area while hovered or dragged.
    pub hover: Hsla,
    /// Thickness of the resting line.
    pub line_width: Pixels,
}

impl ResizeHandleStyle {
    /// Builds the style from a theme's `resize_handle`, `resize_handle_hover`
    /// and `metrics.border_width`.
    pub fn from_theme(theme: &Theme) -> Self {
        Self {
            line: theme.resize_handle,
            hover: theme.resize_handle_hover,
            line_width: px(theme.metrics.border_width),
        }
    }
}

struct RegionResizeDrag {
    region: Region,
    start_size: Pixels,
    origin: Rc<Cell<Point<Pixels>>>,
}

fn region_name(region: Region) -> &'static str {
    match region {
        Region::Left => "left",
        Region::Right => "right",
        Region::Center => "center",
        Region::Floating => "floating",
    }
}
