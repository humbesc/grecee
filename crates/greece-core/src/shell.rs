//! Shells, regions, and responsive panel layout.
//!
//! A [`Shell`] is the full-window layout for the active screen. Built-in
//! shells are [`WorkspaceShell`] (panels around a content area) and
//! [`FullscreenShell`] (a single content region). Every shell publishes a
//! [`LayoutContext`] each frame so screens can read the content-area geometry
//! without knowing which shell is active.

use crate::layout::LayoutContext;
use crate::motion::{self, MotionSettings, Sprung};
use crate::room::{Breakpoints, Room};
use crate::routing::{self, RouterHandle};
use gpui::{
    AnyView, App, Context, Edges, Entity, IntoElement, ParentElement, Pixels, Render, Size, Styled,
    Window, div, px,
};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::time::Instant;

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
    pub height: Option<Pixels>,
}

impl Default for TitleBarOptions {
    fn default() -> Self {
        Self {
            hide: false,
            integrated_controls: false,
            height: None,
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

/// A type-erased panel mounted in a region.
#[derive(Clone)]
pub struct Panel {
    view: AnyView,
    inline_size: Pixels,
    open: bool,
}

impl Panel {
    /// Default inline size for a panel.
    pub const DEFAULT_INLINE_SIZE: Pixels = px(240.0);

    /// Wraps a GPUI view as a panel.
    pub fn new(view: impl Into<AnyView>) -> Self {
        Self {
            view: view.into(),
            inline_size: Self::DEFAULT_INLINE_SIZE,
            open: true,
        }
    }

    /// Sets the panel's desired inline size.
    pub fn inline_size(mut self, inline_size: Pixels) -> Self {
        self.inline_size = inline_size;
        self
    }

    /// Sets whether the panel is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The panel's view.
    pub fn view(&self) -> &AnyView {
        &self.view
    }

    /// The panel's desired inline size.
    pub fn desired_inline_size(&self) -> Pixels {
        self.inline_size
    }

    /// Whether the panel is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Sets the open state without notifying the shell.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }
}

impl<V: Render> From<Entity<V>> for Panel {
    fn from(entity: Entity<V>) -> Self {
        Self::new(entity)
    }
}

/// Spring parameters for panel open/close transitions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelSpring {
    /// Spring stiffness.
    pub stiffness: f32,
    /// Spring damping.
    pub damping: f32,
}

impl Default for PanelSpring {
    fn default() -> Self {
        // Near-critical damping for a unit mass.
        Self {
            stiffness: 170.0,
            damping: 26.0,
        }
    }
}

impl PanelSpring {
    /// Creates spring parameters.
    pub const fn new(stiffness: f32, damping: f32) -> Self {
        Self { stiffness, damping }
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

/// A full-window layout that owns the active screen.
pub trait Shell: Render {
    /// Stable identity used by screen registrations.
    ///
    /// Built-in shells override this. Custom shells that are registered under
    /// a `#[route(shell = "...")]` name should override it as well, or use
    /// `App::shell_named`.
    fn id(&self) -> ShellId {
        ShellId::DEFAULT
    }

    /// Chrome options drawn above this shell.
    fn title_bar_options(&self, cx: &App) -> TitleBarOptions;

    /// Reserved band at the foot of the shell.
    fn footing(&self, window: &Window, cx: &App) -> Footing;

    /// Replaces the content region's view.
    fn set_content(&mut self, view: AnyView, cx: &mut Context<Self>);

    /// Current geometry and navigation state.
    fn layout_context(&self, window: &Window, cx: &App) -> LayoutContext;

    /// Applies the app-level breakpoint configuration.
    ///
    /// Shells that lay out responsive regions can override this. The default
    /// ignores the value.
    fn set_breakpoints(&mut self, breakpoints: Breakpoints, cx: &mut Context<Self>) {
        let _ = (breakpoints, cx);
    }
}

/// A split-panel shell with Left, Right, Top, and Bottom regions.
pub struct WorkspaceShell {
    regions: BTreeMap<Region, Panel>,
    behaviors: BehaviorMap,
    content: Option<AnyView>,
    title_bar: TitleBarOptions,
    footing: Footing,
    breakpoints: Breakpoints,
    spring: PanelSpring,
    springs: BTreeMap<Region, Sprung>,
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
            regions: BTreeMap::new(),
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

    /// Registers `panel` for `region`, replacing any previous registration.
    pub fn region(mut self, region: Region, panel: impl Into<Panel>) -> Self {
        self.regions.insert(region, panel.into());
        self
    }

    /// Registers `panel` for `region` without consuming the shell.
    pub fn set_region(&mut self, region: Region, panel: impl Into<Panel>) {
        self.regions.insert(region, panel.into());
    }

    /// Removes a region registration.
    pub fn remove_region(&mut self, region: Region) -> Option<Panel> {
        self.regions.remove(&region)
    }

    /// Returns true when `region` has a panel.
    pub fn has_region(&self, region: Region) -> bool {
        self.regions.contains_key(&region)
    }

    /// Returns the registered panel.
    pub fn panel(&self, region: Region) -> Option<&Panel> {
        self.regions.get(&region)
    }

    /// Returns the registered panel mutably.
    pub fn panel_mut(&mut self, region: Region) -> Option<&mut Panel> {
        self.regions.get_mut(&region)
    }

    /// Sets a region's open state.
    pub fn set_panel_open(&mut self, region: Region, open: bool) {
        if let Some(panel) = self.regions.get_mut(&region) {
            panel.set_open(open);
        }
    }

    /// Toggles a region's open state, returning the new value.
    pub fn toggle_panel(&mut self, region: Region) -> bool {
        if let Some(panel) = self.regions.get_mut(&region) {
            panel.open = !panel.open;
            panel.open
        } else {
            false
        }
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

    fn behavior_size(behavior: RegionBehavior, panel: &Panel) -> f32 {
        match behavior {
            RegionBehavior::Visible => panel.inline_size.as_f32(),
            RegionBehavior::Collapsed(width) => width.as_f32(),
            RegionBehavior::Overlay | RegionBehavior::Hidden => 0.0,
        }
        .max(0.0)
    }

    fn open_target(panel: &Panel) -> f32 {
        if panel.open { 1.0 } else { 0.0 }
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

    fn current_inline_size(&self, region: Region) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        let behavior = self.behaviors.get(region, self.room);
        px(Self::behavior_size(behavior, panel) * self.current_open_factor(region))
    }

    fn inline_size_for_room(&self, region: Region, room: Room) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        let behavior = self.behaviors.get(region, room);
        px(Self::behavior_size(behavior, panel) * self.current_open_factor(region))
    }

    fn current_overlay_size(&self, region: Region) -> Pixels {
        let Some(panel) = self.regions.get(&region) else {
            return px(0.0);
        };
        let behavior = self.behaviors.get(region, self.room);
        let extent = match behavior {
            RegionBehavior::Overlay => panel.inline_size.as_f32(),
            RegionBehavior::Visible if region == Region::Floating => panel.inline_size.as_f32(),
            _ => 0.0,
        };
        px(extent.max(0.0) * self.current_open_factor(region))
    }

    fn content_width_for_room(&self, viewport_width: Pixels, room: Room) -> Pixels {
        let mut inset = 0.0;
        for region in [Region::Left, Region::Right] {
            let Some(panel) = self.regions.get(&region) else {
                continue;
            };
            let behavior = self.behaviors.get(region, room);
            inset += Self::behavior_size(behavior, panel) * Self::open_target(panel);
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

        let width = self.content_width_for_room(viewport_width, room);
        let candidate = Room::from_width(width.as_f32(), &breakpoints);
        if candidate != room {
            let candidate_width = self.content_width_for_room(viewport_width, candidate);
            let candidate_room = Room::from_width(candidate_width.as_f32(), &breakpoints);
            if candidate_room == candidate {
                room = candidate;
            }
            // When the two candidate rooms are not self-consistent (the panel
            // would toggle between inline and overlay), keep the current room.
            // This hysteresis prevents frame-to-frame oscillation.
        }

        self.room = room;
        self.room_initialized = true;
    }

    #[cfg(test)]
    fn advance_springs(&mut self, dt: f32) {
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
            .map(|panel| panel.view.clone())
            .or_else(|| self.content.clone());
        let mut center = div().flex_1().min_w_0().h_full();
        if let Some(view) = view {
            center = center.child(view);
        }
        center
    }

    fn render_inline_region(&self, region: Region) -> Option<impl IntoElement> {
        let panel = self.regions.get(&region)?;
        let behavior = self.behaviors.get(region, self.room);
        if behavior.is_hidden() || behavior.is_overlay() {
            return None;
        }

        let size = self.current_inline_size(region);
        if size <= px(0.0) {
            return None;
        }

        let mut element = div().flex_none().overflow_hidden();
        element = if region.is_horizontal() {
            element.w(size).h_full()
        } else {
            element.h(size).w_full()
        };
        Some(element.child(panel.view.clone()))
    }

    fn render_overlay_region(&self, region: Region) -> Option<impl IntoElement> {
        let panel = self.regions.get(&region)?;
        let behavior = self.behaviors.get(region, self.room);
        if behavior.is_hidden() || !behavior.is_overlay() || !panel.open {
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
        Some(element.child(panel.view.clone()))
    }

    fn render_floating(&self) -> Option<impl IntoElement> {
        let panel = self.regions.get(&Region::Floating)?;
        if self.behaviors.get(Region::Floating, self.room).is_hidden() || !panel.open {
            return None;
        }
        Some(div().absolute().inset_0().child(panel.view.clone()))
    }
}

fn router_navigation(cx: &App) -> (bool, bool) {
    if cx.try_global::<RouterHandle>().is_some() {
        (routing::can_go_back(cx), routing::can_go_forward(cx))
    } else {
        (false, false)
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
        if let Some(left) = self.render_inline_region(Region::Left) {
            middle = middle.child(left);
        }
        middle = middle.child(self.render_center());
        if let Some(right) = self.render_inline_region(Region::Right) {
            middle = middle.child(right);
        }
        if let Some(left) = self.render_overlay_region(Region::Left) {
            middle = middle.child(left);
        }
        if let Some(right) = self.render_overlay_region(Region::Right) {
            middle = middle.child(right);
        }

        let mut root = div().flex().flex_col().size_full().overflow_hidden();
        if let Some(top) = self.render_inline_region(Region::Top) {
            root = root.child(top);
        }
        root = root.child(middle);
        if let Some(bottom) = self.render_inline_region(Region::Bottom) {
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
}

/// A single full-window content region with no surrounding chrome.
pub struct FullscreenShell {
    content: Option<AnyView>,
    breakpoints: Breakpoints,
}

impl Default for FullscreenShell {
    fn default() -> Self {
        Self::new()
    }
}

impl FullscreenShell {
    /// Creates an empty fullscreen shell.
    pub fn new() -> Self {
        Self {
            content: None,
            breakpoints: Breakpoints::default(),
        }
    }

    /// Sets the initial content view.
    pub fn content(mut self, content: impl Into<AnyView>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Sets breakpoints used to classify the full-window content area.
    pub fn breakpoints(mut self, breakpoints: Breakpoints) -> Self {
        self.breakpoints = breakpoints;
        self
    }
}

impl Render for FullscreenShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let (can_go_back, can_go_forward) = router_navigation(cx);
        LayoutContext::new(
            Room::from_width(viewport.width.as_f32(), &self.breakpoints),
            viewport.width,
            Edges::default(),
            can_go_back,
            can_go_forward,
        )
        .publish(cx);

        let mut root = div().size_full();
        if let Some(content) = self.content.clone() {
            root = root.child(content);
        }
        root
    }
}

impl Shell for FullscreenShell {
    fn id(&self) -> ShellId {
        ShellId::from_static("Fullscreen")
    }

    fn title_bar_options(&self, _cx: &App) -> TitleBarOptions {
        TitleBarOptions::hidden()
    }

    fn footing(&self, _window: &Window, _cx: &App) -> Footing {
        Footing::zero()
    }

    fn set_content(&mut self, view: AnyView, cx: &mut Context<Self>) {
        self.content = Some(view);
        cx.notify();
    }

    fn layout_context(&self, window: &Window, cx: &App) -> LayoutContext {
        let viewport = window.viewport_size();
        let (can_go_back, can_go_forward) = router_navigation(cx);
        LayoutContext::new(
            Room::from_width(viewport.width.as_f32(), &self.breakpoints),
            viewport.width,
            Edges::default(),
            can_go_back,
            can_go_forward,
        )
    }

    fn set_breakpoints(&mut self, breakpoints: Breakpoints, _cx: &mut Context<Self>) {
        self.breakpoints = breakpoints;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::GpuiContextExt;
    use crate::routing::{AnyRoute, Route, RouteKey};
    use gpui::{AppContext, Entity, IntoElement, TestAppContext, VisualTestContext};
    use proptest::prelude::*;
    use std::any::Any;

    const ROOMS: [Room; 4] = [Room::Narrow, Room::Regular, Room::Wide, Room::Spacious];

    struct TestPanel;

    impl Render for TestPanel {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full()
        }
    }

    fn panel(cx: &mut gpui::App) -> Panel {
        Panel::new(cx.new(|_| TestPanel))
    }

    fn test_shell(
        viewport_width: f32,
        left_size: f32,
        configure: impl FnOnce(WorkspaceShell) -> WorkspaceShell,
        cx: &mut TestAppContext,
    ) -> (Entity<WorkspaceShell>, VisualTestContext) {
        let shell = cx.update(|cx| {
            let shell = configure(
                WorkspaceShell::new().region(Region::Left, panel(cx).inline_size(px(left_size))),
            );
            let content = cx.new(|_| TestPanel);
            shell.content(content)
        });

        let window = cx.open_window(Size::new(px(viewport_width), px(800.0)), |_, _| shell);
        let shell = window.entity(cx).expect("shell root entity");
        let visual = VisualTestContext::from_window(window.into(), cx);
        (shell, visual)
    }

    fn read_layout(cx: &mut VisualTestContext) -> LayoutContext {
        cx.update(|_, cx| cx.global::<LayoutContext>().clone())
    }

    #[test]
    fn shell_ids_are_name_based() {
        let workspace = ShellId::default();
        assert_eq!(workspace, ShellId::from_name("Workspace"));
        assert_eq!(workspace.name(), "Workspace");
        assert_eq!(workspace, workspace.clone());

        let fullscreen = ShellId::from_name("Fullscreen");
        assert_ne!(workspace, fullscreen);
        assert_eq!(fullscreen.as_str(), "Fullscreen");
    }

    #[test]
    fn behavior_map_falls_back_to_visible() {
        let map = BehaviorMap::new();
        assert_eq!(map.get(Region::Left, Room::Narrow), RegionBehavior::Visible);
        assert_eq!(
            map.layout_width(Region::Left, Room::Narrow, px(200.0)),
            Some(px(200.0))
        );
    }

    fn behavior_strategy() -> impl Strategy<Value = RegionBehavior> {
        prop_oneof![
            Just(RegionBehavior::Visible),
            (0.0f32..800.0).prop_map(|width| RegionBehavior::Collapsed(px(width))),
            Just(RegionBehavior::Overlay),
            Just(RegionBehavior::Hidden),
        ]
    }

    // Feature: greece-framework, Property 4: RegionBehavior completeness
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(128))]

        #[test]
        fn region_behavior_completeness(
            behaviors in prop::collection::vec(
                behavior_strategy(),
                Region::ALL.len() * ROOMS.len(),
            ),
            declared in 0.0f32..2000.0,
        ) {
            let mut map = BehaviorMap::new();
            for (region_index, region) in Region::ALL.into_iter().enumerate() {
                for (room_index, room) in ROOMS.into_iter().enumerate() {
                    map.set(region, room, behaviors[region_index * ROOMS.len() + room_index]);
                }
            }

            for (region_index, region) in Region::ALL.into_iter().enumerate() {
                for (room_index, room) in ROOMS.into_iter().enumerate() {
                    let behavior = behaviors[region_index * ROOMS.len() + room_index];
                    prop_assert_eq!(map.get(region, room), behavior);

                    let expected = match behavior {
                        RegionBehavior::Visible => Some(px(declared)),
                        RegionBehavior::Collapsed(width) => Some(width),
                        RegionBehavior::Overlay => Some(px(0.0)),
                        RegionBehavior::Hidden => None,
                    };
                    prop_assert_eq!(map.layout_width(region, room, px(declared)), expected);
                }
            }
        }
    }

    #[test]
    fn workspace_defaults_to_narrow_overlay() {
        let behaviors = BehaviorMap::new().at(Region::Left, Room::Narrow, RegionBehavior::Overlay);
        assert_eq!(
            behaviors.get(Region::Left, Room::Narrow),
            RegionBehavior::Overlay
        );
        assert_eq!(
            behaviors.get(Region::Left, Room::Regular),
            RegionBehavior::Visible
        );
    }

    #[gpui::test]
    fn workspace_publishes_layout_for_each_room(cx: &mut TestAppContext) {
        cx.update(routing::init);

        let (_, mut visual) = test_shell(1400.0, 240.0, |shell| shell, cx);
        visual.run_until_parked_with_frame();
        let layout = read_layout(&mut visual);
        assert_eq!(layout.room, Room::Spacious);
        assert_eq!(layout.content_width, px(1160.0));
        assert_eq!(layout.safe_insets.left, px(240.0));

        visual.simulate_resize(Size::new(px(1000.0), px(800.0)));
        visual.run_until_parked_with_frame();
        let layout = read_layout(&mut visual);
        assert_eq!(layout.room, Room::Wide);
        assert_eq!(layout.content_width, px(760.0));
        assert_eq!(layout.safe_insets.left, px(240.0));

        visual.simulate_resize(Size::new(px(720.0), px(800.0)));
        visual.run_until_parked_with_frame();
        let layout = read_layout(&mut visual);
        assert_eq!(layout.room, Room::Regular);
        assert_eq!(layout.content_width, px(480.0));
        assert_eq!(layout.safe_insets.left, px(240.0));

        visual.simulate_resize(Size::new(px(400.0), px(800.0)));
        visual.run_until_parked_with_frame();
        let layout = read_layout(&mut visual);
        assert_eq!(layout.room, Room::Narrow);
        assert_eq!(layout.content_width, px(400.0));
        assert_eq!(layout.safe_insets.left, px(0.0));
    }

    #[gpui::test]
    fn region_behavior_changes_with_room(cx: &mut TestAppContext) {
        cx.update(routing::init);

        let behaviors = BehaviorMap::new()
            .at(Region::Left, Room::Narrow, RegionBehavior::Overlay)
            .at(
                Region::Left,
                Room::Regular,
                RegionBehavior::Collapsed(px(48.0)),
            )
            .at(Region::Left, Room::Wide, RegionBehavior::Visible)
            .at(Region::Left, Room::Spacious, RegionBehavior::Visible);

        let (_, mut visual) = test_shell(700.0, 240.0, |shell| shell.behaviors(behaviors), cx);
        visual.run_until_parked_with_frame();
        let layout = read_layout(&mut visual);
        assert_eq!(layout.room, Room::Regular);
        assert_eq!(layout.safe_insets.left, px(48.0));
        assert_eq!(layout.content_width, px(652.0));

        visual.simulate_resize(Size::new(px(400.0), px(800.0)));
        visual.run_until_parked_with_frame();
        let layout = read_layout(&mut visual);
        assert_eq!(layout.room, Room::Narrow);
        assert_eq!(layout.safe_insets.left, px(0.0));
        assert_eq!(layout.content_width, px(400.0));

        visual.simulate_resize(Size::new(px(1000.0), px(800.0)));
        visual.run_until_parked_with_frame();
        let layout = read_layout(&mut visual);
        assert_eq!(layout.room, Room::Wide);
        assert_eq!(layout.safe_insets.left, px(240.0));
        assert_eq!(layout.content_width, px(760.0));
    }

    #[gpui::test]
    fn room_uses_content_width_not_viewport_width(cx: &mut TestAppContext) {
        cx.update(routing::init);

        let behaviors = BehaviorMap::new()
            .at(Region::Left, Room::Narrow, RegionBehavior::Visible)
            .at(Region::Left, Room::Regular, RegionBehavior::Visible)
            .at(Region::Left, Room::Wide, RegionBehavior::Visible)
            .at(Region::Left, Room::Spacious, RegionBehavior::Visible);

        // Viewport 700 is Regular, but the 300px panel leaves 400px of content.
        let (_, mut visual) = test_shell(700.0, 300.0, |shell| shell.behaviors(behaviors), cx);
        visual.run_until_parked_with_frame();

        visual.update(|_, cx| {
            assert_eq!(cx.global::<LayoutContext>().room, Room::Narrow);
            assert_eq!(cx.room(), Room::Narrow);
            assert_eq!(cx.layout().content_width, px(400.0));
            assert_eq!(cx.layout().safe_insets.left, px(300.0));
        });
    }

    #[gpui::test]
    fn unregistered_regions_are_omitted(cx: &mut TestAppContext) {
        cx.update(routing::init);

        let shell = cx.update(|cx| WorkspaceShell::new().content(cx.new(|_| TestPanel)));
        let window = cx.open_window(Size::new(px(900.0), px(700.0)), |_, _| shell);
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked_with_frame();

        let layout = read_layout(&mut visual);
        assert_eq!(layout.content_width, px(900.0));
        assert_eq!(layout.safe_insets, Edges::default());
        assert_eq!(layout.room, Room::Wide);
    }

    #[gpui::test]
    fn layout_context_includes_router_flags(cx: &mut TestAppContext) {
        #[derive(Clone, Debug, PartialEq, Eq)]
        enum TestRoute {
            Home,
            Detail,
        }

        impl Route for TestRoute {
            fn route_key(&self) -> RouteKey {
                RouteKey::of::<Self>(match self {
                    TestRoute::Home => 0,
                    TestRoute::Detail => 1,
                })
            }
        }

        impl AnyRoute for TestRoute {
            fn route_key(&self) -> RouteKey {
                Route::route_key(self)
            }

            fn as_any(&self) -> &dyn Any {
                self
            }

            fn into_any(self: Box<Self>) -> Box<dyn Any> {
                self
            }

            fn eq_route(&self, other: &dyn AnyRoute) -> bool {
                other.as_any().downcast_ref::<Self>() == Some(self)
            }
        }

        cx.update(|cx| {
            routing::init(cx);
            routing::navigate(TestRoute::Home, cx);
            routing::navigate(TestRoute::Detail, cx);
        });

        let (_, mut visual) = test_shell(900.0, 240.0, |shell| shell, cx);
        visual.run_until_parked_with_frame();

        let layout = read_layout(&mut visual);
        assert!(layout.can_go_back);
        assert!(!layout.can_go_forward);
    }

    #[gpui::test]
    fn panel_open_close_is_driven_by_layout_width(cx: &mut TestAppContext) {
        cx.update(routing::init);

        let (shell, mut visual) = test_shell(900.0, 240.0, |shell| shell, cx);
        visual.run_until_parked_with_frame();
        assert_eq!(read_layout(&mut visual).safe_insets.left, px(240.0));

        shell.update(&mut visual, |shell, cx| {
            shell.set_panel_open(Region::Left, false);
            // Advance the spring deterministically before the next render.
            for _ in 0..240 {
                shell.advance_springs(1.0 / 60.0);
            }
            cx.notify();
        });
        visual.run_until_parked_with_frame();

        let layout = read_layout(&mut visual);
        assert_eq!(layout.safe_insets.left, px(0.0));
        assert_eq!(layout.content_width, px(900.0));
    }

    #[gpui::test]
    fn panel_spring_drives_layout_width_not_transform(cx: &mut TestAppContext) {
        cx.update(routing::init);

        let (shell, mut visual) = test_shell(900.0, 240.0, |shell| shell, cx);
        visual.run_until_parked_with_frame();
        assert_eq!(read_layout(&mut visual).safe_insets.left, px(240.0));

        shell.update(&mut visual, |shell, cx| {
            shell.set_panel_open(Region::Left, false);
            for _ in 0..6 {
                shell.advance_springs(1.0 / 60.0);
            }
            cx.notify();
        });

        let (width, spring) = visual.read(|cx| {
            let shell = shell.read(cx);
            (
                shell.current_inline_size(Region::Left),
                *shell.springs.get(&Region::Left).expect("panel spring"),
            )
        });
        assert!(width > px(0.0));
        assert!(width < px(240.0));
        assert_eq!(spring.stiffness, PanelSpring::default().stiffness);
        assert_eq!(spring.damping, PanelSpring::default().damping);
        assert_eq!(spring.target, 0.0);

        shell.update(&mut visual, |shell, cx| {
            for _ in 0..240 {
                shell.advance_springs(1.0 / 60.0);
            }
            cx.notify();
        });
        visual.run_until_parked_with_frame();
        let layout = read_layout(&mut visual);
        assert_eq!(layout.safe_insets.left, px(0.0));
        assert_eq!(layout.content_width, px(900.0));
    }

    #[gpui::test]
    fn fullscreen_shell_uses_configured_breakpoints(cx: &mut TestAppContext) {
        cx.update(routing::init);

        let breakpoints = Breakpoints::new(0.0, 700.0, 900.0, 1200.0);
        let shell = cx.update(|cx| {
            FullscreenShell::new()
                .breakpoints(breakpoints)
                .content(cx.new(|_| TestPanel))
        });
        let window = cx.open_window(Size::new(px(640.0), px(480.0)), |_, _| shell);
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked_with_frame();

        let layout = read_layout(&mut visual);
        assert_eq!(layout.content_width, px(640.0));
        assert_eq!(layout.room, Room::Narrow);
    }

    #[gpui::test]
    fn fullscreen_shell_hides_chrome_and_fills_content(cx: &mut TestAppContext) {
        cx.update(routing::init);

        let shell = cx.update(|cx| FullscreenShell::new().content(cx.new(|_| TestPanel)));
        let window = cx.open_window(Size::new(px(640.0), px(480.0)), |_, _| shell);
        let shell = window.entity(cx).expect("fullscreen shell");
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked_with_frame();

        visual.update(|window, cx| {
            let layout = cx.global::<LayoutContext>();
            assert_eq!(layout.content_width, px(640.0));
            assert_eq!(layout.room, Room::Regular);
            assert_eq!(layout.safe_insets, Edges::default());

            let shell = shell.read(cx);
            assert_eq!(shell.title_bar_options(cx), TitleBarOptions::hidden());
            assert_eq!(shell.footing(window, cx), Footing::zero());
        });
    }
}
