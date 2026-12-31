//! The split-panel workspace shell.

use crate::layout::LayoutContext;
use crate::motion::{self, MotionSettings, Sprung};
use crate::room::{Breakpoints, Room};
use gpui::{
    AnyView, App, Context, Edges, IntoElement, ParentElement, Pixels, Render, Size, Styled, Window,
    div, px,
};
use std::collections::BTreeMap;
use std::time::Instant;

use super::overrides::RegionOverride;
use super::{
    BehaviorMap, Footing, MIN_CONTENT_GUTTER, Panel, PanelSpring, Region, RegionBehavior,
    RegionGeometry, RegionOverrides, RegionResize, RegionResizer, Shell, ShellGeometry,
    TitleBarOptions, clamp_inline_size, router_navigation,
};

/// Number of [`Room`] variants. A room must repeat within this many steps.
const ROOM_VARIANT_COUNT: usize = 4;

/// Default inline size and resize minimum for the Left and Right regions.
const SIDE_REGION_INLINE_SIZE: Pixels = px(160.0);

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

/// A split-panel shell with Left, Right, Top, and Bottom regions.
pub struct WorkspaceShell {
    /// Shell-level content registered through [`WorkspaceShell::region`].
    defaults: BTreeMap<Region, Panel>,
    /// Effective content for the active screen: defaults plus overrides.
    regions: BTreeMap<Region, Panel>,
    /// Overrides supplied by the active screen.
    overrides: RegionOverrides,
    /// Shell-level resize declarations, limits, and user-selected sizes.
    resizer: RegionResizer,
    behaviors: BehaviorMap,
    content: Option<AnyView>,
    title_bar: TitleBarOptions,
    footing: Footing,
    breakpoints: Breakpoints,
    spring: PanelSpring,
    pub(super) springs: BTreeMap<Region, Sprung>,
    room: Room,
    room_initialized: bool,
    last_tick: Option<Instant>,
}

impl Default for WorkspaceShell {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkspaceShell {
    /// Creates an empty workspace shell.
    ///
    /// The default behavior map treats the Left and Right regions
    /// symmetrically: [`RegionBehavior::Overlay`] in [`Room::Narrow`],
    /// [`RegionBehavior::Collapsed`] at 160 logical pixels in
    /// [`Room::Regular`], and [`RegionBehavior::Visible`] in [`Room::Wide`]
    /// and [`Room::Spacious`]. Both regions also start with a 160px minimum
    /// resize size. Top and Bottom keep their default visible behavior.
    pub fn new() -> Self {
        let mut behaviors = BehaviorMap::new();
        let mut resizer = RegionResizer::new();
        for region in [Region::Left, Region::Right] {
            behaviors.set(region, Room::Narrow, RegionBehavior::Overlay);
            behaviors.set(
                region,
                Room::Regular,
                RegionBehavior::Collapsed(SIDE_REGION_INLINE_SIZE),
            );
            behaviors.set(region, Room::Wide, RegionBehavior::Visible);
            behaviors.set(region, Room::Spacious, RegionBehavior::Visible);
            resizer.set_region_resize(region, RegionResize::new(SIDE_REGION_INLINE_SIZE, None));
        }

        Self {
            defaults: BTreeMap::new(),
            regions: BTreeMap::new(),
            overrides: RegionOverrides::new(),
            resizer,
            behaviors,
            content: None,
            title_bar: TitleBarOptions::default(),
            footing: Footing::zero(),
            breakpoints: Breakpoints::default(),
            spring: PanelSpring::default(),
            springs: BTreeMap::new(),
            room: Room::Narrow,
            room_initialized: false,
            last_tick: None,
        }
    }

    /// Registers shell-level default `panel` for `region`, replacing any
    /// previous default.
    ///
    /// Defaults are visible application code: the shell stores them and uses
    /// them for every screen unless that screen's [`RegionOverrides`] replaces
    /// or hides the region.
    pub fn region(mut self, region: Region, panel: impl Into<Panel>) -> Self {
        self.set_region(region, panel);
        self
    }

    /// Registers shell-level default `panel` for `region` without consuming
    /// the shell.
    pub fn set_region(&mut self, region: Region, panel: impl Into<Panel>) {
        self.defaults.insert(region, panel.into());
        self.rebuild_effective_regions();
    }

    /// Removes shell-level default content for `region`.
    ///
    /// An active screen override for the same region remains in effect.
    pub fn remove_region(&mut self, region: Region) -> Option<Panel> {
        let removed = self.defaults.remove(&region);
        self.rebuild_effective_regions();
        removed
    }

    /// Returns true when `region` has effective content for the active screen.
    pub fn has_region(&self, region: Region) -> bool {
        self.regions.contains_key(&region)
    }

    /// Returns the effective panel for the active screen.
    pub fn panel(&self, region: Region) -> Option<&Panel> {
        self.regions.get(&region)
    }

    /// Returns the effective panel for the active screen mutably.
    ///
    /// Mutations affect only the active screen's effective content. Shell-level
    /// defaults are available through [`WorkspaceShell::default_panel`].
    pub fn panel_mut(&mut self, region: Region) -> Option<&mut Panel> {
        self.regions.get_mut(&region)
    }

    /// Returns the shell-level default panel, ignoring screen overrides.
    pub fn default_panel(&self, region: Region) -> Option<&Panel> {
        self.defaults.get(&region)
    }

    /// Returns true when shell-level default content exists for `region`.
    pub fn has_default_region(&self, region: Region) -> bool {
        self.defaults.contains_key(&region)
    }

    /// Declares whether `region` can be resized by the user.
    ///
    /// This is shell-level configuration, independent of panel content and
    /// per-screen overrides.
    pub fn resizable(mut self, region: Region, resizable: bool) -> Self {
        self.resizer.set_resizable(region, resizable);
        self
    }

    /// Sets optional resize limits for `region`.
    pub fn region_resize(mut self, region: Region, resize: RegionResize) -> Self {
        self.resizer.set_region_resize(region, resize);
        self
    }

    /// Replaces the shared region resize state.
    pub fn region_resizer(mut self, resizer: RegionResizer) -> Self {
        self.resizer = resizer;
        self
    }

    /// Returns the shared region resize state.
    pub fn resizer(&self) -> &RegionResizer {
        &self.resizer
    }

    /// Returns the shared region resize state mutably.
    pub fn resizer_mut(&mut self) -> &mut RegionResizer {
        &mut self.resizer
    }

    /// Returns the user-resized inline size for `region`, if it has been
    /// dragged during this shell's lifetime.
    pub fn resized_inline_size(&self, region: Region) -> Option<Pixels> {
        self.resizer.resized_inline_size(region)
    }

    /// Returns true when `region` should show a drag handle at `room`.
    ///
    /// Handles belong to effective, open edge regions that the shell declared
    /// resizable and whose current behavior is [`RegionBehavior::Visible`] or
    /// [`RegionBehavior::Overlay`]. Hidden, Collapsed, Center, and Floating
    /// regions never get a handle.
    pub(super) fn resize_handle_visible(&self, region: Region, room: Room) -> bool {
        let Some(panel) = self.regions.get(&region) else {
            return false;
        };
        if !self.resizer.is_resizable(region) || !panel.is_open() {
            return false;
        }
        matches!(
            self.behaviors.get(region, room),
            RegionBehavior::Visible | RegionBehavior::Overlay
        )
    }

    /// Applies a dragged size to `region`, clamped to the shell-level limits.
    ///
    /// Returns the stored size, or `None` when the region has no effective
    /// resizable panel.
    pub(super) fn resize_region(&mut self, region: Region, size: Pixels) -> Option<Pixels> {
        self.regions.get(&region)?;
        self.resizer.resize_region(region, size)
    }

    /// The inline size used for `region`, including any user resize and the
    /// shell-level resize limits.
    fn resolved_inline_size(&self, region: Region, panel: &Panel) -> Pixels {
        self.resizer
            .resolved_inline_size(region, panel.desired_inline_size())
    }

    /// Sets a region's open state.
    ///
    /// When the region inherits the shell default, the default's open state is
    /// updated too so it persists across screens. An override panel keeps its
    /// own state for the active screen only.
    pub fn set_panel_open(&mut self, region: Region, open: bool) {
        if let Some(panel) = self.regions.get_mut(&region) {
            panel.set_open(open);
        }
        if !self.overrides.contains(region) {
            if let Some(panel) = self.defaults.get_mut(&region) {
                panel.set_open(open);
            }
        }
    }

    /// Toggles a region's open state, returning the new value.
    pub fn toggle_panel(&mut self, region: Region) -> bool {
        let open = match self.regions.get(&region) {
            Some(panel) => !panel.is_open(),
            None => return false,
        };
        self.set_panel_open(region, open);
        open
    }

    fn rebuild_effective_regions(&mut self) {
        let mut effective = self.defaults.clone();
        for region in Region::ALL {
            match self.overrides.get(region) {
                Some(RegionOverride::Panel(panel)) => {
                    effective.insert(region, panel.clone());
                }
                Some(RegionOverride::Hidden) => {
                    effective.remove(&region);
                }
                None => {}
            }
        }
        self.regions = effective;
        self.springs
            .retain(|region, _| self.regions.contains_key(region));
    }

    /// Replaces the behavior map.
    pub fn behaviors(mut self, behaviors: BehaviorMap) -> Self {
        self.behaviors = behaviors;
        self
    }

    /// Declares one behavior entry.
    pub fn behavior(mut self, region: Region, room: Room, behavior: RegionBehavior) -> Self {
        self.behaviors.set(region, room, behavior);
        self
    }

    /// Returns the behavior map.
    pub fn behavior_map(&self) -> &BehaviorMap {
        &self.behaviors
    }

    /// Sets breakpoints used to classify the content area.
    pub fn breakpoints(mut self, breakpoints: Breakpoints) -> Self {
        self.breakpoints = breakpoints;
        self
    }

    /// Configures the panel spring.
    pub fn spring(mut self, stiffness: f32, damping: f32) -> Self {
        self.spring = PanelSpring::new(stiffness, damping);
        self
    }

    /// Configures the panel spring from a [`PanelSpring`] value.
    pub fn spring_config(mut self, spring: PanelSpring) -> Self {
        self.spring = spring;
        self
    }

    /// Sets the initial content view.
    pub fn content(mut self, content: impl Into<AnyView>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Sets title bar options.
    pub fn with_title_bar_options(mut self, options: TitleBarOptions) -> Self {
        self.title_bar = options;
        self
    }

    /// Sets the footing descriptor.
    pub fn with_footing(mut self, footing: Footing) -> Self {
        self.footing = footing;
        self
    }

    /// The room used to resolve behaviors for the current layout.
    pub fn behavior_room(&self) -> Room {
        self.room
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
        self.apply_available_inline_sizes(&mut resizer, viewport, room);
        self.geometry_for_room_with(&resizer, viewport, room)
    }

    fn geometry_for_room(&self, viewport: Size<Pixels>, room: Room) -> ShellGeometry {
        self.geometry_for_room_with(&self.resizer, viewport, room)
    }

    fn geometry_for_room_with(
        &self,
        resizer: &RegionResizer,
        viewport: Size<Pixels>,
        room: Room,
    ) -> ShellGeometry {
        let mut regions = Vec::new();
        let mut left = 0.0;
        let mut right = 0.0;
        let mut top = 0.0;
        let mut bottom = 0.0;

        for region in Region::ALL {
            if !self.regions.contains_key(&region) {
                continue;
            }

            let behavior = self.behaviors.get(region, room);
            let inline_size = self.inline_size_for_room_with(resizer, region, room);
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

        let content_width = px((viewport.width.as_f32() - left - right).max(0.0));
        let content_room = Room::from_width(content_width.as_f32(), &self.breakpoints);

        ShellGeometry {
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
        self.behavior_inline_size_with(&self.resizer, region, room, panel)
    }

    fn behavior_inline_size_with(
        &self,
        resizer: &RegionResizer,
        region: Region,
        room: Room,
        panel: &Panel,
    ) -> Pixels {
        let behavior = self.behaviors.get(region, room);
        match behavior {
            RegionBehavior::Visible => {
                resizer.resolved_inline_size(region, panel.desired_inline_size())
            }
            RegionBehavior::Collapsed(width) => width.max(px(0.0)),
            RegionBehavior::Overlay | RegionBehavior::Hidden => px(0.0),
        }
    }

    fn open_target(panel: &Panel) -> f32 {
        if panel.is_open() { 1.0 } else { 0.0 }
    }

    fn current_open_factor(&self, region: Region) -> f32 {
        let Some(panel) = self.regions.get(&region) else {
            return 0.0;
        };
        let target = Self::open_target(panel);
        self.springs
            .get(&region)
            .map(|state| state.value)
            .unwrap_or(target)
            .clamp(0.0, 1.0)
    }

    pub(super) fn current_inline_size(&self, region: Region) -> Pixels {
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
    ) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        px(self
            .behavior_inline_size_with(resizer, region, room, panel)
            .as_f32()
            * self.current_open_factor(region))
    }

    fn current_overlay_size(&self, region: Region) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        let behavior = self.behaviors.get(region, self.room);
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
        self.content_width_for_room_with(&self.resizer, viewport_width, room)
    }

    fn content_width_for_room_with(
        &self,
        resizer: &RegionResizer,
        viewport_width: Pixels,
        room: Room,
    ) -> Pixels {
        let mut inset = 0.0;
        for region in [Region::Left, Region::Right] {
            let Some(panel) = self.regions.get(&region) else {
                continue;
            };
            inset += self
                .behavior_inline_size_with(resizer, region, room, panel)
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
    ) -> AvailableRegionSize {
        let Some(panel) = self.regions.get(&region) else {
            return AvailableRegionSize::fixed(px(0.0));
        };
        if !panel.is_open() {
            return AvailableRegionSize::fixed(px(0.0));
        }

        match self.behaviors.get(region, room) {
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
    ) -> BTreeMap<Region, Pixels> {
        let left = self.available_region_size(&self.resizer, Region::Left, room);
        let right = self.available_region_size(&self.resizer, Region::Right, room);
        let top = self.available_region_size(&self.resizer, Region::Top, room);
        let bottom = self.available_region_size(&self.resizer, Region::Bottom, room);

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
    ) {
        for (region, size) in self.available_inline_sizes(viewport, room) {
            resizer.set_available_inline_size(region, size);
        }
    }

    fn publish_available_inline_sizes(&mut self, viewport: Size<Pixels>, room: Room) {
        let available = self.available_inline_sizes(viewport, room);
        for (region, size) in available {
            self.resizer.set_available_inline_size(region, size);
        }
    }

    fn resolve_room(&mut self, viewport: Size<Pixels>) {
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

    #[cfg(test)]
    pub(super) fn advance_springs(&mut self, dt: f32) {
        self.advance_springs_with(dt, MotionSettings::default());
    }

    fn advance_springs_with(&mut self, dt: f32, settings: MotionSettings) {
        let spring_config = self.spring;
        for region in Region::ALL {
            let Some(panel) = self.regions.get(&region) else {
                continue;
            };
            let target = Self::open_target(panel);

            if !self.springs.contains_key(&region) {
                self.springs.insert(
                    region,
                    Sprung::with_config(
                        target,
                        target,
                        spring_config.stiffness,
                        spring_config.damping,
                        0.01,
                    ),
                );
            }

            let spring = self
                .springs
                .get_mut(&region)
                .expect("panel spring was just inserted");
            spring.stiffness = spring_config.stiffness;
            spring.damping = spring_config.damping;
            spring.target = target;
            spring.follow_with(dt, settings.pace, settings.reduce_motion);
        }
    }

    fn animation_pending(&self) -> bool {
        self.springs.iter().any(|(region, spring)| {
            let Some(panel) = self.regions.get(region) else {
                return false;
            };
            spring.target == Self::open_target(panel) && !spring.resting()
        })
    }

    fn render_center(&self) -> impl IntoElement {
        let view = self
            .regions
            .get(&Region::Center)
            .map(|panel| panel.view().clone())
            .or_else(|| self.content.clone());
        let mut center = div().flex_1().min_w_0().h_full();
        if let Some(view) = view {
            center = center.child(view);
        }
        center
    }

    fn render_inline_region(
        &self,
        region: Region,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let panel = self.regions.get(&region)?;
        let behavior = self.behaviors.get(region, self.room);
        if behavior.is_hidden() || behavior.is_overlay() {
            return None;
        }

        let size = self.current_inline_size(region);
        let show_handle = self.resize_handle_visible(region, self.room);
        if size <= px(0.0) && !show_handle {
            return None;
        }

        let handle_size = if show_handle {
            RegionResizer::HANDLE_SIZE
        } else {
            px(0.0)
        };
        let content_size = (size - handle_size).max(px(0.0));
        let content = div()
            .flex_none()
            .overflow_hidden()
            .child(panel.view().clone());

        match region {
            Region::Left => {
                let mut wrapper = div()
                    .relative()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .w(size)
                    .h_full()
                    .child(content.w(content_size).h_full());
                if show_handle {
                    if let Some(handle) = self.render_resize_handle(region, size, cx) {
                        wrapper = wrapper.child(handle);
                    }
                }
                Some(wrapper)
            }
            Region::Right => {
                let mut wrapper = div()
                    .relative()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .flex_none()
                    .w(size)
                    .h_full()
                    .child(content.w(content_size).h_full());
                if show_handle {
                    if let Some(handle) = self.render_resize_handle(region, size, cx) {
                        wrapper = wrapper.child(handle);
                    }
                }
                Some(wrapper)
            }
            Region::Top => {
                let mut wrapper = div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w_full()
                    .h(size)
                    .child(content.h(content_size).w_full());
                if show_handle {
                    if let Some(handle) = self.render_resize_handle(region, size, cx) {
                        wrapper = wrapper.child(handle);
                    }
                }
                Some(wrapper)
            }
            Region::Bottom => {
                let mut wrapper = div()
                    .relative()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .flex_none()
                    .w_full()
                    .h(size)
                    .child(content.h(content_size).w_full());
                if show_handle {
                    if let Some(handle) = self.render_resize_handle(region, size, cx) {
                        wrapper = wrapper.child(handle);
                    }
                }
                Some(wrapper)
            }
            Region::Center | Region::Floating => None,
        }
    }

    fn render_resize_handle(
        &self,
        region: Region,
        start_size: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let shell = cx.weak_entity();
        self.resizer
            .resize_handle(region, start_size, move |size, _window, cx| {
                let _ = shell.update(cx, |shell, cx| {
                    if shell.resize_region(region, size).is_some() {
                        cx.notify();
                    }
                });
            })
    }

    /// Renders an overlay at its resolved resized size.
    ///
    /// Overlay regions share the same resize handles as inline regions. The
    /// shared handle places itself on the inner edge (Right for Left, Left for
    /// Right, Bottom for Top, Top for Bottom), inside the overlay wrapper and
    /// above the panel content so the overlay can be dragged back to inline.
    fn render_overlay_region(
        &self,
        region: Region,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let panel = self.regions.get(&region)?;
        let behavior = self.behaviors.get(region, self.room);
        if behavior.is_hidden() || !behavior.is_overlay() || !panel.is_open() {
            return None;
        }

        let size = self.current_overlay_size(region);
        let show_handle = self.resize_handle_visible(region, self.room);
        if size <= px(0.0) && !show_handle {
            return None;
        }

        let mut element = div().absolute();
        element = match region {
            Region::Left => element.left_0().top_0().bottom_0().w(size),
            Region::Right => element.right_0().top_0().bottom_0().w(size),
            Region::Top => element.left_0().right_0().top_0().h(size),
            Region::Bottom => element.left_0().right_0().bottom_0().h(size),
            Region::Center | Region::Floating => element.inset_0(),
        };
        // Clip panel content to the overlay, but keep the wrapper's overflow
        // visible so a zero-sized overlay still exposes its resize handle.
        let content = div()
            .size_full()
            .overflow_hidden()
            .child(panel.view().clone());
        // Paint the handle after the panel so it sits above panel content.
        element = element.child(content);
        if show_handle {
            if let Some(handle) = self.render_resize_handle(region, size, cx) {
                element = element.child(handle);
            }
        }
        Some(element)
    }

    fn render_floating(&self) -> Option<impl IntoElement> {
        let panel = self.regions.get(&Region::Floating)?;
        if self.behaviors.get(Region::Floating, self.room).is_hidden() || !panel.is_open() {
            return None;
        }
        Some(div().absolute().inset_0().child(panel.view().clone()))
    }
}

impl Render for WorkspaceShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        self.publish_available_inline_sizes(viewport, self.room);
        self.resolve_room(viewport);

        let now = Instant::now();
        let dt = self
            .last_tick
            .map(|last| now.duration_since(last).as_secs_f32().min(0.1))
            .unwrap_or(0.0);
        self.last_tick = Some(now);
        self.advance_springs_with(dt, MotionSettings::from_app(cx));

        let geometry = self.geometry_for_room(viewport, self.room);
        let (can_go_back, can_go_forward) = router_navigation(cx);
        LayoutContext::new(
            geometry.room,
            geometry.content_width,
            geometry.safe_insets,
            can_go_back,
            can_go_forward,
        )
        .publish(cx);

        motion::request_frame_if_needed(window, self.animation_pending());

        let mut middle = div().flex().flex_row().flex_1().min_w_0();
        if let Some(left) = self.render_inline_region(Region::Left, cx) {
            middle = middle.child(left);
        }
        middle = middle.child(self.render_center());
        if let Some(right) = self.render_inline_region(Region::Right, cx) {
            middle = middle.child(right);
        }
        if let Some(left) = self.render_overlay_region(Region::Left, cx) {
            middle = middle.child(left);
        }
        if let Some(right) = self.render_overlay_region(Region::Right, cx) {
            middle = middle.child(right);
        }

        let mut root = div().flex().flex_col().size_full().overflow_hidden();
        if let Some(top) = self.render_inline_region(Region::Top, cx) {
            root = root.child(top);
        }
        root = root.child(middle);
        if let Some(bottom) = self.render_inline_region(Region::Bottom, cx) {
            root = root.child(bottom);
        }
        if let Some(top) = self.render_overlay_region(Region::Top, cx) {
            root = root.child(top);
        }
        if let Some(bottom) = self.render_overlay_region(Region::Bottom, cx) {
            root = root.child(bottom);
        }
        if let Some(floating) = self.render_floating() {
            root = root.child(floating);
        }
        root
    }
}

impl Shell for WorkspaceShell {
    fn title_bar_options(&self, _cx: &App) -> TitleBarOptions {
        self.title_bar
    }

    fn footing(&self, _window: &Window, _cx: &App) -> Footing {
        self.footing
    }

    fn set_content(&mut self, view: AnyView, cx: &mut Context<Self>) {
        self.content = Some(view);
        cx.notify();
    }

    fn layout_context(&self, window: &Window, cx: &App) -> LayoutContext {
        let geometry = self.geometry(window.viewport_size());
        let (can_go_back, can_go_forward) = router_navigation(cx);
        LayoutContext::new(
            geometry.room,
            geometry.content_width,
            geometry.safe_insets,
            can_go_back,
            can_go_forward,
        )
    }

    fn set_breakpoints(&mut self, breakpoints: Breakpoints, _cx: &mut Context<Self>) {
        self.breakpoints = breakpoints;
    }

    fn set_region_overrides(&mut self, overrides: RegionOverrides, cx: &mut Context<Self>) {
        self.overrides = overrides;
        // Springs belong to the previously active screen's effective panels.
        // Rebuild from the new effective panels so no stale open factor leaks
        // across a screen or shell change.
        self.springs.clear();
        self.rebuild_effective_regions();
        cx.notify();
    }
}
