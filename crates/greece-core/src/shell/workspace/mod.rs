//! The split-panel workspace shell.

use crate::app::TitleBarContent;
use crate::layout::LayoutContext;
use crate::motion::{self, MotionSettings, Sprung};
use crate::nav::NavRegistry;
use crate::room::{AppWidth, Breakpoints, Room};
use gpui::{
    AnyView, App, Context, FocusHandle, IntoElement, ParentElement, Pixels, Render, Styled,
    Subscription, Window, div, px,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

mod bars;
mod layout;
mod nav;
mod regions;
mod springs;

use super::overrides::RegionOverride;
use super::{
    BehaviorMap, Footing, Panel, PanelSpring, Region, RegionBehavior, RegionOverrides,
    RegionResize, RegionResizer, Shell, TitleBarOptions, router_navigation,
};

/// Real minimum visible size for ordinary side regions.
pub(super) const SIDE_REGION_MIN_SIZE: Pixels = px(150.0);
/// Width restored when a drag-hidden side panel is toggled back on.
pub(super) const SIDE_TOGGLE_RESTORE_SIZE: Pixels = px(151.0);

/// A split-panel shell with Left, Right, Top, and Bottom regions.
pub struct WorkspaceShell {
    /// Shell-level content registered through [`WorkspaceShell::region`].
    pub(super) defaults: BTreeMap<Region, Panel>,
    /// Effective content for the active screen: defaults plus overrides.
    pub(super) regions: BTreeMap<Region, Panel>,
    /// Overrides supplied by the active screen.
    pub(super) overrides: RegionOverrides,
    /// Shell-level resize declarations, limits, and user-selected sizes.
    pub(super) resizer: RegionResizer,
    pub(super) behaviors: BehaviorMap,
    pub(super) content: Option<AnyView>,
    title_bar: TitleBarOptions,
    title_bar_content: TitleBarContent,
    footing: Footing,
    pub(super) breakpoints: Breakpoints,
    pub(super) spring: PanelSpring,
    pub(super) springs: BTreeMap<Region, Sprung>,
    pub(super) room: Room,
    pub(super) room_initialized: bool,
    last_tick: Option<Instant>,
    /// Left/Right regions currently using the adaptive default behavior.
    pub(super) adaptive_side_regions: BTreeSet<Region>,
    /// Side regions hidden because the user dragged below the real minimum.
    pub(super) side_hidden_by_drag: BTreeSet<Region>,
    pub(super) app_width: AppWidth,
    pub(super) nav_bar: bool,
    pub(super) nav_visible: bool,
    pub(super) nav_hovered: bool,
    pub(super) top_bar: crate::bar::BarContent,
    pub(super) bottom_bar: crate::bar::BarContent,
    pub(super) bar_top_visible: bool,
    pub(super) bar_bottom_visible: bool,
    pub(super) top_overflow_open: bool,
    pub(super) bottom_overflow_open: bool,
    pub(super) top_focus: Option<FocusHandle>,
    pub(super) bottom_focus: Option<FocusHandle>,
    pub(super) top_focus_subscription: Option<Subscription>,
    pub(super) bottom_focus_subscription: Option<Subscription>,
}

impl Default for WorkspaceShell {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkspaceShell {
    /// Creates an empty workspace shell.
    ///
    /// Ordinary Left and Right panels use the adaptive [`AppWidth`] rules:
    /// hidden when Narrow, capped at 200px when Regular, and restored to
    /// their last expanded size when Wide or Spacious. Their real resize
    /// minimum is 150px; dragging below it hides the panel. Top and Bottom
    /// keep the content-based behavior map and dynamic sizing model.
    ///
    /// The default nav bar is available as the Left region when no
    /// user-provided Left panel exists and nav metadata has been registered.
    pub fn new() -> Self {
        let behaviors = BehaviorMap::new();
        let mut resizer = RegionResizer::new();
        for region in [Region::Left, Region::Right] {
            resizer.set_region_resize(region, RegionResize::new(SIDE_REGION_MIN_SIZE, None));
        }

        let mut adaptive_side_regions = BTreeSet::new();
        adaptive_side_regions.insert(Region::Left);
        adaptive_side_regions.insert(Region::Right);

        Self {
            defaults: BTreeMap::new(),
            regions: BTreeMap::new(),
            overrides: RegionOverrides::new(),
            resizer,
            behaviors,
            content: None,
            title_bar: TitleBarOptions::default(),
            title_bar_content: TitleBarContent::default(),
            footing: Footing::zero(),
            breakpoints: Breakpoints::default(),
            spring: PanelSpring::default(),
            springs: BTreeMap::new(),
            room: Room::Narrow,
            room_initialized: false,
            last_tick: None,
            adaptive_side_regions,
            side_hidden_by_drag: BTreeSet::new(),
            app_width: AppWidth::Narrow,
            nav_bar: true,
            nav_visible: false,
            nav_hovered: false,
            top_bar: crate::bar::BarContent::new(),
            bottom_bar: crate::bar::BarContent::new(),
            bar_top_visible: false,
            bar_bottom_visible: false,
            top_overflow_open: false,
            bottom_overflow_open: false,
            top_focus: None,
            bottom_focus: None,
            top_focus_subscription: None,
            bottom_focus_subscription: None,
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
        if region == Region::Left && self.nav_active() {
            return true;
        }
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

    pub(super) fn update_chrome(&mut self, cx: &App) {
        let has_nav_entries = cx
            .try_global::<NavRegistry>()
            .is_some_and(|registry| !registry.is_empty());
        self.nav_visible = self.nav_bar && has_nav_entries && !self.user_left_supplied();
        if self.app_width != AppWidth::Narrow {
            self.nav_hovered = false;
        }

        self.bar_top_visible = self.top_bar.has_content();
        let has_left_panel = self.regions.contains_key(&Region::Left);
        let has_right_panel = self.regions.contains_key(&Region::Right);
        let has_bottom_panel = self.regions.contains_key(&Region::Bottom);
        self.bar_bottom_visible = self.bottom_bar.has_content()
            || !has_bottom_panel && (has_left_panel || has_right_panel);
    }

    /// Applies a dragged size to `region`, clamped to the shell-level limits.
    ///
    /// Returns the stored size, or `None` when the region has no effective
    /// resizable panel.
    pub(super) fn resize_region(&mut self, region: Region, size: Pixels) -> Option<Pixels> {
        if region == Region::Left && self.nav_active() {
            return self.resizer.resize_region(region, size);
        }
        self.regions.get(&region)?;
        if self.adaptive_side_regions.contains(&region)
            && matches!(region, Region::Left | Region::Right)
        {
            if size < SIDE_REGION_MIN_SIZE {
                self.side_hidden_by_drag.insert(region);
                return Some(size);
            }
            self.side_hidden_by_drag.remove(&region);
        }
        self.resizer.resize_region(region, size)
    }

    /// Sets a region's open state.
    ///
    /// When the region inherits the shell default, the default's open state is
    /// updated too so it persists across screens. An override panel keeps its
    /// own state for the active screen only.
    pub fn set_panel_open(&mut self, region: Region, open: bool) {
        if open
            && matches!(region, Region::Left | Region::Right)
            && self.side_hidden_by_drag.remove(&region)
        {
            let _ = self.resizer.resize_region(region, SIDE_TOGGLE_RESTORE_SIZE);
        }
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
            Some(panel) => {
                let effectively_open = panel.is_open()
                    && !(self.adaptive_side_regions.contains(&region)
                        && self.side_hidden_by_drag.contains(&region));
                !effectively_open
            }
            None => return false,
        };
        self.set_panel_open(region, open);
        open
    }

    pub(super) fn rebuild_effective_regions(&mut self) {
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
    ///
    /// Left/Right entries in the supplied map opt those regions out of the
    /// adaptive default behavior. Top and Bottom always use the map.
    pub fn behaviors(mut self, behaviors: BehaviorMap) -> Self {
        for region in [Region::Left, Region::Right] {
            if behaviors.declares(region) {
                self.adaptive_side_regions.remove(&region);
            }
        }
        self.behaviors = behaviors;
        self
    }

    /// Declares one behavior entry.
    pub fn behavior(mut self, region: Region, room: Room, behavior: RegionBehavior) -> Self {
        if matches!(region, Region::Left | Region::Right) {
            self.adaptive_side_regions.remove(&region);
        }
        self.behaviors.set(region, room, behavior);
        self
    }

    /// Returns the behavior map.
    pub fn behavior_map(&self) -> &BehaviorMap {
        &self.behaviors
    }

    /// Resolves `region`'s behavior at the current AppWidth and Room.
    pub fn resolved_behavior(&self, region: Region) -> RegionBehavior {
        self.effective_behavior_for_room(region, self.app_width, self.room)
    }

    /// Enables or disables the default nav bar for this shell.
    pub fn nav_bar(mut self, nav_bar: bool) -> Self {
        self.nav_bar = nav_bar;
        self
    }

    /// Returns true when the default nav bar is enabled.
    pub fn has_nav_bar(&self) -> bool {
        self.nav_bar
    }

    /// Sets breakpoints used to classify the content area and AppWidth.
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

    /// Sets title bar custom content.
    pub fn with_title_bar_content(mut self, content: TitleBarContent) -> Self {
        self.title_bar_content = content;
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

    /// The full-application width class used for side-region decisions.
    pub fn app_width(&self) -> AppWidth {
        self.app_width
    }
}

impl Render for WorkspaceShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        self.app_width = AppWidth::from_width(viewport.width.as_f32(), &self.breakpoints);
        self.update_chrome(cx);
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
        .with_app_width(geometry.app_width)
        .publish(cx);

        motion::request_frame_if_needed(window, self.animation_pending());

        let mut middle = div().flex().flex_row().flex_1().min_w_0();
        if self.nav_active() {
            if let Some(nav) = self.render_nav_region(window, cx) {
                middle = middle.child(nav);
            }
        } else if let Some(left) = self.render_inline_region(Region::Left, cx) {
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
        if self.bar_top_visible {
            if let Some(top) = self.render_bar_region(Region::Top, window, cx) {
                root = root.child(top);
            }
        } else if let Some(top) = self.render_inline_region(Region::Top, cx) {
            root = root.child(top);
        }
        root = root.child(middle);
        if self.bar_bottom_visible {
            if let Some(bottom) = self.render_bar_region(Region::Bottom, window, cx) {
                root = root.child(bottom);
            }
        } else if let Some(bottom) = self.render_inline_region(Region::Bottom, cx) {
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

    fn title_bar_content(&self, _cx: &App) -> TitleBarContent {
        self.title_bar_content.clone()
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
        .with_app_width(geometry.app_width)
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

    fn set_bar_content(
        &mut self,
        top: crate::bar::BarContent,
        bottom: crate::bar::BarContent,
        cx: &mut Context<Self>,
    ) {
        self.top_bar = top;
        self.bottom_bar = bottom;
        self.top_overflow_open = false;
        self.bottom_overflow_open = false;
        self.top_focus_subscription = None;
        self.bottom_focus_subscription = None;
        cx.notify();
    }
}
