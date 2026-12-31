//! The split-panel workspace shell.

use crate::layout::LayoutContext;
use crate::motion::{self, MotionSettings, Sprung};
use crate::room::{Breakpoints, Room};
use gpui::{
    AnyView, App, AppContext, Context, CursorStyle, DragMoveEvent, Edges, Empty,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, Render, Size,
    StatefulInteractiveElement, Styled, Window, div, px, rgb,
};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;

use super::overrides::RegionOverride;
use super::panel::clamp_inline_size;
use super::{
    BehaviorMap, Footing, Panel, PanelSpring, Region, RegionBehavior, RegionGeometry,
    RegionOverrides, Shell, ShellGeometry, TitleBarOptions, router_navigation,
};

/// Number of [`Room`] variants. A room must repeat within this many steps.
const ROOM_VARIANT_COUNT: usize = 4;
/// Thickness of the draggable edge inside a resizable inline region.
const RESIZE_HANDLE_SIZE: Pixels = px(5.0);

struct RegionResize {
    region: Region,
    start_size: Pixels,
    origin: Rc<Cell<Point<Pixels>>>,
}

/// Returns the size produced by dragging an inline region's handle.
///
/// Left and Top grow as the pointer moves right/down. Right and Bottom grow as
/// the pointer moves left/up.
pub(super) fn resized_size_for_drag(
    region: Region,
    start_size: Pixels,
    delta: Pixels,
) -> Option<Pixels> {
    match region {
        Region::Left | Region::Top => Some(start_size + delta),
        Region::Right | Region::Bottom => Some(start_size - delta),
        Region::Center | Region::Floating => None,
    }
}

fn region_name(region: Region) -> &'static str {
    match region {
        Region::Left => "left",
        Region::Right => "right",
        Region::Top => "top",
        Region::Bottom => "bottom",
        Region::Center => "center",
        Region::Floating => "floating",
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
    /// User-selected inline sizes, keyed by region so they survive screen and
    /// override changes for the lifetime of this shell.
    resized_sizes: BTreeMap<Region, Pixels>,
    /// Pointer position when the current resize drag began. Shared across
    /// frames so the drag listener reads the same origin after a redraw.
    resize_origin: Rc<Cell<Point<Pixels>>>,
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
    /// The default behavior map sends the Left region to
    /// [`RegionBehavior::Overlay`] in the [`Room::Narrow`] room.
    pub fn new() -> Self {
        let mut behaviors = BehaviorMap::new();
        behaviors.set(Region::Left, Room::Narrow, RegionBehavior::Overlay);

        Self {
            defaults: BTreeMap::new(),
            regions: BTreeMap::new(),
            overrides: RegionOverrides::new(),
            resized_sizes: BTreeMap::new(),
            resize_origin: Rc::new(Cell::new(Point::default())),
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

    /// Returns the user-resized inline size for `region`, if it has been
    /// dragged during this shell's lifetime.
    pub fn resized_inline_size(&self, region: Region) -> Option<Pixels> {
        self.resized_sizes.get(&region).copied()
    }

    /// Returns true when `region` should show a drag handle at `room`.
    ///
    /// Handles belong to effective, open, resizable regions whose current
    /// behavior is [`RegionBehavior::Visible`]. Overlay, Hidden, Collapsed,
    /// Center, and Floating regions never get a handle.
    pub(super) fn resize_handle_visible(&self, region: Region, room: Room) -> bool {
        let Some(panel) = self.regions.get(&region) else {
            return false;
        };
        if !panel.is_resizable()
            || !panel.is_open()
            || !(region.is_horizontal() || region.is_vertical())
        {
            return false;
        }
        if self.behaviors.get(region, room) != RegionBehavior::Visible {
            return false;
        }
        true
    }

    /// Applies a dragged size to `region`, clamped to the panel's bounds.
    ///
    /// Returns the stored size, or `None` when the region has no effective
    /// resizable panel.
    pub(super) fn resize_region(&mut self, region: Region, size: Pixels) -> Option<Pixels> {
        let panel = self.regions.get(&region)?;
        if !panel.is_resizable() {
            return None;
        }
        let size = panel.clamp_inline_size(size);
        self.resized_sizes.insert(region, size);
        Some(size)
    }

    /// The inline size used for `region`, including any user resize and the
    /// effective panel's constraints.
    fn resolved_inline_size(&self, region: Region, panel: &Panel) -> Pixels {
        let requested = self
            .resized_sizes
            .get(&region)
            .copied()
            .unwrap_or_else(|| panel.desired_inline_size());
        clamp_inline_size(
            requested,
            panel.min_inline_size_value(),
            panel.max_inline_size_value(),
        )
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
    pub fn geometry(&self, viewport: Size<Pixels>) -> ShellGeometry {
        let room = if self.room_initialized {
            self.room
        } else {
            Room::from_width(viewport.width.as_f32(), &self.breakpoints)
        };
        self.geometry_for_room(viewport, room)
    }

    fn geometry_for_room(&self, viewport: Size<Pixels>, room: Room) -> ShellGeometry {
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
            let inline_size = self.inline_size_for_room(region, room);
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
        let behavior = self.behaviors.get(region, room);
        match behavior {
            RegionBehavior::Visible => self.resolved_inline_size(region, panel),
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

    fn inline_size_for_room(&self, region: Region, room: Room) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        px(self.behavior_inline_size(region, room, panel).as_f32()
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
        let mut inset = 0.0;
        for region in [Region::Left, Region::Right] {
            let Some(panel) = self.regions.get(&region) else {
                continue;
            };
            inset +=
                self.behavior_inline_size(region, room, panel).as_f32() * Self::open_target(panel);
        }
        px((viewport_width.as_f32() - inset).max(0.0))
    }

    fn resolve_room(&mut self, viewport_width: Pixels) {
        let breakpoints = self.breakpoints;
        let mut room = if self.room_initialized {
            self.room
        } else {
            Room::from_width(viewport_width.as_f32(), &breakpoints)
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

            let width = self.content_width_for_room(viewport_width, room);
            let next = Room::from_width(width.as_f32(), &breakpoints);
            if next == room {
                break;
            }
            room = next;
        }

        self.room = room;
        self.room_initialized = true;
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
            RESIZE_HANDLE_SIZE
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
                    wrapper = wrapper.child(self.render_resize_handle(region, size, cx));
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
                    wrapper = wrapper.child(self.render_resize_handle(region, size, cx));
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
                    wrapper = wrapper.child(self.render_resize_handle(region, size, cx));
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
                    wrapper = wrapper.child(self.render_resize_handle(region, size, cx));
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
    ) -> impl IntoElement {
        let name = region_name(region);
        let horizontal = region.is_horizontal();
        let cursor = if horizontal {
            CursorStyle::ResizeLeftRight
        } else {
            CursorStyle::ResizeUpDown
        };
        let origin = self.resize_origin.clone();
        let mouse_down_origin = origin.clone();
        let drag_origin = origin;

        let mut handle = div()
            .id(format!("greece-region-resize-{name}"))
            .debug_selector(move || format!("greece-region-resize-{name}"))
            .absolute()
            .bg(rgb(0x8b949e).opacity(0.18))
            .hover(|style| style.bg(rgb(0xadb5bf).opacity(0.5)))
            .cursor(cursor)
            .occlude()
            .on_mouse_down(MouseButton::Left, move |event, _, _| {
                mouse_down_origin.set(event.position);
            })
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<RegionResize>, _, cx| {
                    let drag = event.drag(cx);
                    if drag.region != region {
                        return;
                    }
                    let origin = drag.origin.get();
                    let delta = if horizontal {
                        event.event.position.x - origin.x
                    } else {
                        event.event.position.y - origin.y
                    };
                    let Some(size) = resized_size_for_drag(region, drag.start_size, delta) else {
                        return;
                    };
                    if this.resize_region(region, size).is_some() {
                        cx.notify();
                    }
                }),
            )
            .on_drag(
                RegionResize {
                    region,
                    start_size,
                    origin: drag_origin,
                },
                |_, _, _, cx| cx.new(|_| Empty),
            );

        handle = if horizontal {
            handle.top_0().bottom_0().w(RESIZE_HANDLE_SIZE)
        } else {
            handle.left_0().right_0().h(RESIZE_HANDLE_SIZE)
        };

        match region {
            Region::Left => {
                if start_size <= px(0.0) {
                    handle.left_0()
                } else {
                    handle.right_0()
                }
            }
            Region::Right => {
                if start_size <= px(0.0) {
                    handle.right_0()
                } else {
                    handle.left_0()
                }
            }
            Region::Top => {
                if start_size <= px(0.0) {
                    handle.top_0()
                } else {
                    handle.bottom_0()
                }
            }
            Region::Bottom => {
                if start_size <= px(0.0) {
                    handle.bottom_0()
                } else {
                    handle.top_0()
                }
            }
            Region::Center | Region::Floating => handle,
        }
    }

    fn render_overlay_region(&self, region: Region) -> Option<impl IntoElement> {
        let panel = self.regions.get(&region)?;
        let behavior = self.behaviors.get(region, self.room);
        if behavior.is_hidden() || !behavior.is_overlay() || !panel.is_open() {
            return None;
        }

        let size = self.current_overlay_size(region);
        if size <= px(0.0) {
            return None;
        }

        let mut element = div().absolute().overflow_hidden();
        element = match region {
            Region::Left => element.left_0().top_0().bottom_0().w(size),
            Region::Right => element.right_0().top_0().bottom_0().w(size),
            Region::Top => element.left_0().right_0().top_0().h(size),
            Region::Bottom => element.left_0().right_0().bottom_0().h(size),
            Region::Center | Region::Floating => element.inset_0(),
        };
        Some(element.child(panel.view().clone()))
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
        self.resolve_room(viewport.width);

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
        if let Some(left) = self.render_overlay_region(Region::Left) {
            middle = middle.child(left);
        }
        if let Some(right) = self.render_overlay_region(Region::Right) {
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
        if let Some(top) = self.render_overlay_region(Region::Top) {
            root = root.child(top);
        }
        if let Some(bottom) = self.render_overlay_region(Region::Bottom) {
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
