//! Layout helpers for [`WorkspaceShell`].

use crate::room::{AppWidth, Room};
use gpui::{Edges, Pixels, Size, px};
use std::collections::BTreeMap;

use super::super::{
    MIN_CONTENT_GUTTER, Panel, Region, RegionBehavior, RegionGeometry, RegionResizer,
    ShellGeometry, clamp_inline_size,
};
use super::nav::NAV_RAIL_WIDTH;
use super::{SIDE_REGION_MIN_SIZE, WorkspaceShell};

/// Number of [`Room`] variants. A room must repeat within this many steps.
const ROOM_VARIANT_COUNT: usize = 4;

/// A region's size contribution when computing dynamic available limits.
#[derive(Clone, Copy, Debug)]
struct AvailableRegionSize {
    /// Size before the dynamic limit is applied.
    base: Pixels,
    /// Minimum size when the region can be dynamically reduced.
    min: Pixels,
    /// True when a dynamic limit can change the region's size.
    flexible: bool,
}

impl AvailableRegionSize {
    const fn fixed(size: Pixels) -> Self {
        Self {
            base: size,
            min: size,
            flexible: false,
        }
    }

    const fn flexible(base: Pixels, min: Pixels) -> Self {
        Self {
            base,
            min,
            flexible: true,
        }
    }
}

impl WorkspaceShell {
    /// Returns true when `region` should show a drag handle at `room`.
    ///
    /// Handles belong to effective, open edge regions that the shell declared
    /// resizable and whose current behavior is [`RegionBehavior::Visible`] or
    /// [`RegionBehavior::Overlay`]. Hidden, Collapsed, Center, and Floating
    /// regions never get a handle.
    pub(in crate::shell) fn resize_handle_visible(&self, region: Region, _room: Room) -> bool {
        if region == Region::Left && self.nav_active() {
            if self.app_width != AppWidth::Wide && self.app_width != AppWidth::Spacious {
                return false;
            }
            return self.resizer.is_resizable(region);
        }
        let Some(panel) = self.regions.get(&region) else {
            return false;
        };
        if !self.resizer.is_resizable(region) || !panel.is_open() {
            return false;
        }
        if self.bar_top_visible && region == Region::Top
            || self.bar_bottom_visible && region == Region::Bottom
        {
            return false;
        }
        matches!(
            self.effective_behavior_for_room(region, self.app_width, _room),
            RegionBehavior::Visible | RegionBehavior::Overlay
        )
    }

    pub(super) fn adaptive_side_behavior(
        &self,
        region: Region,
        app_width: AppWidth,
    ) -> RegionBehavior {
        if self.side_hidden_by_drag.contains(&region) {
            return RegionBehavior::Hidden;
        }
        let Some(panel) = self.regions.get(&region) else {
            return RegionBehavior::Hidden;
        };
        match app_width {
            AppWidth::Narrow => RegionBehavior::Hidden,
            AppWidth::Regular => {
                let current = self
                    .resizer
                    .resized_inline_size(region)
                    .unwrap_or_else(|| panel.desired_inline_size());
                if current < SIDE_REGION_MIN_SIZE {
                    RegionBehavior::Hidden
                } else if current > px(200.0) {
                    RegionBehavior::Collapsed(px(200.0))
                } else {
                    RegionBehavior::Visible
                }
            }
            AppWidth::Wide | AppWidth::Spacious => RegionBehavior::Visible,
        }
    }

    pub(super) fn effective_behavior(&self, region: Region, app_width: AppWidth) -> RegionBehavior {
        self.effective_behavior_for_room(region, app_width, self.room)
    }

    pub(super) fn effective_behavior_for_room(
        &self,
        region: Region,
        app_width: AppWidth,
        room: Room,
    ) -> RegionBehavior {
        if self.adaptive_side_regions.contains(&region)
            && matches!(region, Region::Left | Region::Right)
        {
            self.adaptive_side_behavior(region, app_width)
        } else {
            self.behaviors.get(region, room)
        }
    }

    /// The inline size used for `region`, including any user resize and the
    /// shell-level resize limits.
    pub(super) fn resolved_inline_size(&self, region: Region, panel: &Panel) -> Pixels {
        self.resizer
            .resolved_inline_size(region, panel.desired_inline_size())
    }

    /// Resolves the current geometry for `viewport`.
    ///
    /// The returned geometry includes the dynamic available-size limits for
    /// this viewport, even when called before the next render.
    pub fn geometry(&self, viewport: Size<Pixels>) -> ShellGeometry {
        let room = if self.room_initialized {
            self.room
        } else {
            Room::from_width(viewport.width.as_f32(), &self.breakpoints)
        };
        let mut resizer = self.resizer.clone();
        let app_width = AppWidth::from_width(viewport.width.as_f32(), &self.breakpoints);
        self.apply_available_inline_sizes(&mut resizer, viewport, room, app_width);
        self.geometry_for_room_with(&resizer, viewport, room, app_width)
    }

    pub(super) fn geometry_for_room(&self, viewport: Size<Pixels>, room: Room) -> ShellGeometry {
        let app_width = AppWidth::from_width(viewport.width.as_f32(), &self.breakpoints);
        self.geometry_for_room_with(&self.resizer, viewport, room, app_width)
    }

    fn geometry_for_room_with(
        &self,
        resizer: &RegionResizer,
        viewport: Size<Pixels>,
        room: Room,
        app_width: AppWidth,
    ) -> ShellGeometry {
        let mut regions = Vec::new();
        let mut left = 0.0;
        let mut right = 0.0;
        let mut top = 0.0;
        let mut bottom = 0.0;
        let nav_active = self.nav_active();
        let top_bar_active = self.bar_top_visible;
        let bottom_bar_active = self.bar_bottom_visible;

        for region in Region::ALL {
            if region == Region::Left && nav_active
                || region == Region::Top && top_bar_active
                || region == Region::Bottom && bottom_bar_active
            {
                continue;
            }
            if !self.regions.contains_key(&region) {
                continue;
            }

            let behavior = self.effective_behavior_for_room(region, app_width, room);
            let inline_size = self.inline_size_for_room_with(resizer, region, room, app_width);
            if region != Region::Center && region != Region::Floating {
                match region {
                    Region::Left => left = inline_size.as_f32(),
                    Region::Right => right = inline_size.as_f32(),
                    Region::Top => top = inline_size.as_f32(),
                    Region::Bottom => bottom = inline_size.as_f32(),
                    Region::Center | Region::Floating => {}
                }
            }

            regions.push(RegionGeometry {
                region,
                behavior,
                inline_size,
            });
        }

        if nav_active {
            let inline_size = self.nav_inline_size(app_width);
            left = inline_size.as_f32();
            regions.push(RegionGeometry {
                region: Region::Left,
                behavior: self.nav_behavior(app_width),
                inline_size,
            });
        }
        if top_bar_active {
            let inline_size = self.top_bar.inline_height();
            top = inline_size.as_f32();
            regions.push(RegionGeometry {
                region: Region::Top,
                behavior: RegionBehavior::Visible,
                inline_size,
            });
        }
        if bottom_bar_active {
            let inline_size = self.bottom_bar.inline_height();
            bottom = inline_size.as_f32();
            regions.push(RegionGeometry {
                region: Region::Bottom,
                behavior: RegionBehavior::Visible,
                inline_size,
            });
        }

        let content_width = px((viewport.width.as_f32() - left - right).max(0.0));
        let content_room = Room::from_width(content_width.as_f32(), &self.breakpoints);

        ShellGeometry {
            app_width,
            room: content_room,
            content_width,
            safe_insets: Edges {
                top: px(top),
                right: px(right),
                bottom: px(bottom),
                left: px(left),
            },
            regions,
        }
    }

    fn behavior_inline_size(&self, region: Region, room: Room, panel: &Panel) -> Pixels {
        self.behavior_inline_size_with(&self.resizer, region, room, self.app_width, panel)
    }

    fn behavior_inline_size_with(
        &self,
        resizer: &RegionResizer,
        region: Region,
        room: Room,
        app_width: AppWidth,
        panel: &Panel,
    ) -> Pixels {
        let behavior = self.effective_behavior_for_room(region, app_width, room);
        match behavior {
            RegionBehavior::Visible => {
                resizer.resolved_inline_size(region, panel.desired_inline_size())
            }
            RegionBehavior::Collapsed(width) => width.max(px(0.0)),
            RegionBehavior::Overlay | RegionBehavior::Hidden => px(0.0),
        }
    }

    pub(in crate::shell) fn current_inline_size(&self, region: Region) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        px(self.behavior_inline_size(region, self.room, panel).as_f32()
            * self.current_open_factor(region))
    }

    fn inline_size_for_room_with(
        &self,
        resizer: &RegionResizer,
        region: Region,
        room: Room,
        app_width: AppWidth,
    ) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        px(self
            .behavior_inline_size_with(resizer, region, room, app_width, panel)
            .as_f32()
            * self.current_open_factor(region))
    }

    pub(super) fn current_overlay_size(&self, region: Region) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        let behavior = self.effective_behavior(region, self.app_width);
        let extent = match behavior {
            RegionBehavior::Overlay => self.resolved_inline_size(region, panel),
            RegionBehavior::Visible if region == Region::Floating => {
                self.resolved_inline_size(region, panel)
            }
            _ => px(0.0),
        };
        px(extent.as_f32() * self.current_open_factor(region))
    }

    fn content_width_for_room(&self, viewport_width: Pixels, room: Room) -> Pixels {
        let app_width = AppWidth::from_width(viewport_width.as_f32(), &self.breakpoints);
        self.content_width_for_room_with(&self.resizer, viewport_width, room, app_width)
    }

    fn content_width_for_room_with(
        &self,
        resizer: &RegionResizer,
        viewport_width: Pixels,
        room: Room,
        app_width: AppWidth,
    ) -> Pixels {
        let mut inset = 0.0;
        if self.nav_active() {
            inset += self.nav_inline_size(app_width).as_f32();
        }
        for region in [Region::Left, Region::Right] {
            if region == Region::Left && self.nav_active() {
                continue;
            }
            let Some(panel) = self.regions.get(&region) else {
                continue;
            };
            inset += self
                .behavior_inline_size_with(resizer, region, room, app_width, panel)
                .as_f32()
                * Self::open_target(panel);
        }
        px((viewport_width.as_f32() - inset).max(0.0))
    }

    /// Returns the effective size contribution of `region` at `room`.
    ///
    /// The result is used to measure the space left for the opposite region.
    /// It deliberately uses the static resize limits and the open target, not
    /// the dynamic limit or the in-flight spring: using an already dynamically
    /// clamped size would make two opposite regions feed back into each other,
    /// and using the spring would make the limit change during every frame of
    /// an open/close animation.
    fn available_region_size(
        &self,
        resizer: &RegionResizer,
        region: Region,
        room: Room,
        app_width: AppWidth,
    ) -> AvailableRegionSize {
        if region == Region::Left && self.nav_active() {
            let size = self.nav_inline_size(app_width);
            return match app_width {
                AppWidth::Wide | AppWidth::Spacious => {
                    AvailableRegionSize::flexible(size, NAV_RAIL_WIDTH)
                }
                AppWidth::Narrow | AppWidth::Regular => AvailableRegionSize::fixed(size),
            };
        }
        if region == Region::Top && self.bar_top_visible {
            return AvailableRegionSize::fixed(self.top_bar.inline_height());
        }
        if region == Region::Bottom && self.bar_bottom_visible {
            return AvailableRegionSize::fixed(self.bottom_bar.inline_height());
        }
        let Some(panel) = self.regions.get(&region) else {
            return AvailableRegionSize::fixed(px(0.0));
        };
        if !panel.is_open() {
            return AvailableRegionSize::fixed(px(0.0));
        }

        match self.effective_behavior_for_room(region, app_width, room) {
            RegionBehavior::Visible | RegionBehavior::Overlay => {
                let base = resizer
                    .resolved_inline_size_without_available(region, panel.desired_inline_size());
                let min = resizer.resize_config(region).min_inline_size;
                AvailableRegionSize::flexible(base, min)
            }
            RegionBehavior::Collapsed(width) => AvailableRegionSize::fixed(width.max(px(0.0))),
            RegionBehavior::Hidden => AvailableRegionSize::fixed(px(0.0)),
        }
    }

    /// Resolves the final sizes of two opposite regions for an available
    /// extent. The result is a fixed point of the rule "each region may use
    /// the space left by the other, minus the content gutter".
    fn resolve_available_pair(
        extent: Pixels,
        a: AvailableRegionSize,
        b: AvailableRegionSize,
    ) -> (Pixels, Pixels) {
        let total = (extent - MIN_CONTENT_GUTTER).max(px(0.0));
        match (a.flexible, b.flexible) {
            (false, false) => (a.base, b.base),
            (true, false) => {
                let available = (total - b.base).max(px(0.0));
                (clamp_inline_size(a.base, a.min, Some(available)), b.base)
            }
            (false, true) => {
                let available = (total - a.base).max(px(0.0));
                (a.base, clamp_inline_size(b.base, b.min, Some(available)))
            }
            (true, true) => Self::allocate_flexible_pair(total, a, b),
        }
    }

    /// Splits `total` between two flexible regions without oscillation.
    ///
    /// When the regions fit, both keep their base size. Otherwise the smaller
    /// base is preserved and the larger takes the rest, unless both exceed
    /// half of the available extent, in which case they share it equally.
    /// Minimums win when the viewport is too small.
    fn allocate_flexible_pair(
        total: Pixels,
        a: AvailableRegionSize,
        b: AvailableRegionSize,
    ) -> (Pixels, Pixels) {
        let a_base = a.base.max(a.min);
        let b_base = b.base.max(b.min);
        if a_base + b_base <= total {
            return (a_base, b_base);
        }
        if a.min + b.min >= total {
            return (a.min, b.min);
        }

        let half = px(total.as_f32() * 0.5);
        let (mut a_size, mut b_size) = if a_base.min(b_base) <= half {
            if a_base <= b_base {
                (a_base, (total - a_base).max(px(0.0)))
            } else {
                ((total - b_base).max(px(0.0)), b_base)
            }
        } else {
            (half, half)
        };

        a_size = a_size.max(a.min);
        b_size = b_size.max(b.min);
        if a_size + b_size > total {
            if a_size == a.min && b_size > b.min {
                b_size = (total - a_size).max(b.min);
            } else if b_size == b.min && a_size > a.min {
                a_size = (total - b_size).max(a.min);
            }
        }
        (a_size, b_size)
    }

    /// Computes the dynamic available inline size for every edge region.
    fn available_inline_sizes(
        &self,
        viewport: Size<Pixels>,
        room: Room,
        app_width: AppWidth,
    ) -> BTreeMap<Region, Pixels> {
        let left = self.available_region_size(&self.resizer, Region::Left, room, app_width);
        let right = self.available_region_size(&self.resizer, Region::Right, room, app_width);
        let top = self.available_region_size(&self.resizer, Region::Top, room, app_width);
        let bottom = self.available_region_size(&self.resizer, Region::Bottom, room, app_width);

        let (left_size, right_size) = Self::resolve_available_pair(viewport.width, left, right);
        let (top_size, bottom_size) = Self::resolve_available_pair(viewport.height, top, bottom);

        let mut available = BTreeMap::new();
        available.insert(
            Region::Left,
            (viewport.width - right_size - MIN_CONTENT_GUTTER).max(px(0.0)),
        );
        available.insert(
            Region::Right,
            (viewport.width - left_size - MIN_CONTENT_GUTTER).max(px(0.0)),
        );
        available.insert(
            Region::Top,
            (viewport.height - bottom_size - MIN_CONTENT_GUTTER).max(px(0.0)),
        );
        available.insert(
            Region::Bottom,
            (viewport.height - top_size - MIN_CONTENT_GUTTER).max(px(0.0)),
        );
        available
    }

    fn apply_available_inline_sizes(
        &self,
        resizer: &mut RegionResizer,
        viewport: Size<Pixels>,
        room: Room,
        app_width: AppWidth,
    ) {
        for (region, size) in self.available_inline_sizes(viewport, room, app_width) {
            resizer.set_available_inline_size(region, size);
        }
    }

    pub(super) fn publish_available_inline_sizes(&mut self, viewport: Size<Pixels>, room: Room) {
        let available = self.available_inline_sizes(viewport, room, self.app_width);
        for (region, size) in available {
            self.resizer.set_available_inline_size(region, size);
        }
    }

    pub(super) fn resolve_room(&mut self, viewport: Size<Pixels>) {
        let breakpoints = self.breakpoints;
        let mut room = if self.room_initialized {
            self.room
        } else {
            Room::from_width(viewport.width.as_f32(), &breakpoints)
        };

        // Iterate the room/content-width feedback loop. A fixed point is
        // stable, so stop there. Otherwise the finite room set must repeat,
        // which means the layout oscillates between inline and compact panel
        // behaviors. Pick the most compact room in that cycle so panels move
        // toward compact behavior instead of keeping content squeezed.
        let mut visited = [Room::Narrow; ROOM_VARIANT_COUNT];
        let mut visited_len = 0;

        for step in 0..=ROOM_VARIANT_COUNT {
            if let Some(cycle_start) = visited[..visited_len].iter().position(|&seen| seen == room)
            {
                room = visited[cycle_start..visited_len]
                    .iter()
                    .copied()
                    .min()
                    .expect("a detected room cycle contains at least one room");
                break;
            }

            // Four distinct rooms fill the array; a fifth step must repeat.
            // This guard keeps the fixed-size bookkeeping panic-free.
            if step == ROOM_VARIANT_COUNT {
                break;
            }
            visited[visited_len] = room;
            visited_len += 1;

            // The dynamic limits belong to the candidate room. Publishing
            // them before measuring keeps the room/content feedback
            // deterministic.
            self.publish_available_inline_sizes(viewport, room);
            let width = self.content_width_for_room(viewport.width, room);
            let next = Room::from_width(width.as_f32(), &breakpoints);
            if next == room {
                break;
            }
            room = next;
        }

        self.room = room;
        self.room_initialized = true;
        self.publish_available_inline_sizes(viewport, room);
    }
}
