//! The builder and query API `WorkspaceShell` has always had.
//!
//! These methods forward to the modules. A method for a module the shell does
//! not have does nothing and returns the empty answer, so a shell without
//! `Sides` ignores `region(..)` instead of failing.

use crate::app::TitleBarContent;
use crate::room::{AppWidth, Breakpoints, Room};
use crate::shell::{
    BehaviorMap, Panel, PanelSpring, Region, RegionBehavior, RegionResize, RegionResizer,
    ShellGeometry, TitleBarOptions,
};
use gpui::{Pixels, Size};

use super::frame::Env;
use super::host::{ShellHost, ShellLayout};

impl<L: ShellLayout> ShellHost<L> {
    /// Registers shell-level default `panel` for `region`.
    ///
    /// Defaults apply to every screen unless that screen's
    /// [`RegionOverrides`](crate::shell::RegionOverrides) replaces or hides
    /// the region.
    pub fn region(mut self, region: Region, panel: impl Into<Panel>) -> Self {
        self.set_region(region, panel);
        self
    }

    /// Registers shell-level default `panel` for `region` without consuming
    /// the shell.
    pub fn set_region(&mut self, region: Region, panel: impl Into<Panel>) {
        if let Some(sides) = &mut self.modules_mut().sides {
            sides.set_region(region, panel);
        }
    }

    /// Removes shell-level default content for `region`.
    pub fn remove_region(&mut self, region: Region) -> Option<Panel> {
        self.modules_mut().sides.as_mut()?.remove_region(region)
    }

    /// True when `region` has effective content for the active screen.
    pub fn has_region(&self, region: Region) -> bool {
        if region == Region::Left && self.modules().nav_owns_left() {
            return true;
        }
        self.modules()
            .sides
            .as_ref()
            .is_some_and(|sides| sides.has_panel(region))
    }

    /// The effective panel for the active screen.
    pub fn panel(&self, region: Region) -> Option<&Panel> {
        self.modules().sides.as_ref()?.panel(region)
    }

    /// The effective panel for the active screen, mutably.
    pub fn panel_mut(&mut self, region: Region) -> Option<&mut Panel> {
        self.modules_mut().sides.as_mut()?.panel_mut(region)
    }

    /// The shell-level default panel, ignoring screen overrides.
    pub fn default_panel(&self, region: Region) -> Option<&Panel> {
        self.modules().sides.as_ref()?.default_panel(region)
    }

    /// True when shell-level default content exists for `region`.
    pub fn has_default_region(&self, region: Region) -> bool {
        self.modules()
            .sides
            .as_ref()
            .is_some_and(|sides| sides.has_default_region(region))
    }

    /// Declares whether `region` can be resized by the user.
    pub fn resizable(mut self, region: Region, resizable: bool) -> Self {
        self.modules_mut()
            .resize
            .resizer_mut()
            .set_resizable(region, resizable);
        self
    }

    /// Sets optional resize limits for `region`.
    pub fn region_resize(mut self, region: Region, resize: RegionResize) -> Self {
        self.modules_mut()
            .resize
            .resizer_mut()
            .set_region_resize(region, resize);
        self
    }

    /// Replaces the shared region resize state.
    pub fn region_resizer(mut self, resizer: RegionResizer) -> Self {
        *self.modules_mut().resize.resizer_mut() = resizer;
        self
    }

    /// The shared region resize state.
    pub fn resizer(&self) -> &RegionResizer {
        self.modules().resize.resizer()
    }

    /// The shared region resize state, mutably.
    pub fn resizer_mut(&mut self) -> &mut RegionResizer {
        self.modules_mut().resize.resizer_mut()
    }

    /// The user-resized inline size for `region`, if it was dragged.
    pub fn resized_inline_size(&self, region: Region) -> Option<Pixels> {
        self.resizer().resized_inline_size(region)
    }

    /// Sets a region's open state.
    ///
    /// When the region inherits the shell default, the default's open state is
    /// updated too so it persists across screens.
    pub fn set_panel_open(&mut self, region: Region, open: bool) {
        let modules = self.modules_mut();
        if let Some(sides) = &mut modules.sides {
            sides.set_panel_open(modules.resize.resizer_mut(), region, open);
        }
    }

    /// Toggles a region's open state, returning the new value.
    pub fn toggle_panel(&mut self, region: Region) -> bool {
        self.modules_mut().toggle_panel(region)
    }

    /// Replaces the behavior map. Left/Right entries opt those regions out of
    /// the adaptive default.
    pub fn behaviors(self, behaviors: BehaviorMap) -> Self {
        self.map_sides(|sides| sides.behaviors(behaviors))
    }

    /// Declares one behavior entry.
    pub fn behavior(self, region: Region, room: Room, behavior: RegionBehavior) -> Self {
        self.map_sides(|sides| sides.behavior(region, room, behavior))
    }

    /// Configures the panel spring.
    pub fn spring(self, stiffness: f32, damping: f32) -> Self {
        self.map_sides(|sides| sides.spring(stiffness, damping))
    }

    /// Configures the panel spring from a [`PanelSpring`] value.
    pub fn spring_config(self, spring: PanelSpring) -> Self {
        self.map_sides(|sides| sides.spring_config(spring))
    }

    fn map_sides(mut self, f: impl FnOnce(super::modules::Sides) -> super::modules::Sides) -> Self {
        let modules = self.modules_mut();
        modules.sides = modules.sides.take().map(f);
        self
    }

    /// The behavior map.
    ///
    /// Empty when the shell has no `Sides`.
    pub fn behavior_map(&self) -> &BehaviorMap {
        static EMPTY: std::sync::OnceLock<BehaviorMap> = std::sync::OnceLock::new();
        match &self.modules().sides {
            Some(sides) => sides.behavior_map(),
            None => EMPTY.get_or_init(BehaviorMap::new),
        }
    }

    /// Resolves `region`'s behavior at the current AppWidth and Room.
    pub fn resolved_behavior(&self, region: Region) -> RegionBehavior {
        let env = self.cached_env();
        self.modules()
            .with_frame(&env, |frame| match &self.modules().sides {
                Some(sides) => sides.behavior_of(region, frame),
                None => RegionBehavior::Hidden,
            })
    }

    /// Enables or disables the default nav bar.
    pub fn nav_bar(mut self, nav_bar: bool) -> Self {
        if let Some(nav) = &mut self.modules_mut().nav {
            nav.set_enabled(nav_bar);
        }
        self
    }

    /// True when the default nav bar is enabled.
    pub fn has_nav_bar(&self) -> bool {
        self.modules()
            .nav
            .as_ref()
            .is_some_and(|nav| nav.is_enabled())
    }

    /// Sets title bar options.
    pub fn with_title_bar_options(mut self, options: TitleBarOptions) -> Self {
        self.modules_mut().title_bar.set_options(options);
        self
    }

    /// Sets title bar custom content.
    pub fn with_title_bar_content(mut self, content: TitleBarContent) -> Self {
        self.modules_mut().title_bar.set_content(content);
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

    /// Resolves the current geometry for `viewport`, including the dynamic
    /// available-size limits, even when called before the next render.
    pub fn geometry(&self, viewport: Size<Pixels>) -> ShellGeometry {
        let room = if self.room_initialized {
            self.room
        } else {
            Room::from_width(viewport.width.as_f32(), &self.breakpoints)
        };
        self.modules().geometry_settled(&self.env(viewport, room))
    }

    /// The facts of the last layout, without a viewport.
    fn cached_env(&self) -> Env {
        Env {
            app_width: self.app_width,
            ..self.env(Size::default(), self.room)
        }
    }

    /// Applies a dragged size to `region`.
    #[cfg(test)]
    pub(in crate::shell) fn resize_region(
        &mut self,
        region: Region,
        size: Pixels,
    ) -> Option<Pixels> {
        self.modules_mut().resize_region(region, size)
    }

    /// True when `region` should show a drag handle at `room`.
    #[cfg(test)]
    pub(in crate::shell) fn resize_handle_visible(&self, region: Region, room: Room) -> bool {
        let env = Env {
            room,
            ..self.cached_env()
        };
        self.modules().resize_handle_visible(region, &env)
    }

    /// The inline size `region` takes now.
    #[cfg(test)]
    pub(in crate::shell) fn current_inline_size(&self, region: Region) -> Pixels {
        let env = self.cached_env();
        self.modules().with_frame(&env, |frame| {
            self.modules()
                .sides
                .as_ref()
                .map_or(gpui::px(0.0), |sides| sides.inline_size(region, frame))
        })
    }

    /// Advances the panel springs by `dt` seconds.
    #[cfg(test)]
    pub(in crate::shell) fn advance_springs(&mut self, dt: f32) {
        if let Some(sides) = &mut self.modules_mut().sides {
            sides.advance_springs(dt, crate::motion::MotionSettings::default());
        }
    }
}

impl<L: ShellLayout> ShellHost<L> {
    /// The breakpoints in use.
    pub fn breakpoint_config(&self) -> Breakpoints {
        self.breakpoints
    }
}
