//! The sides module: Left and Right panels with adaptive behavior.
//!
//! Owns the panels (shell defaults plus per-screen overrides), their
//! behaviors per width class, the open and close springs and the set of
//! panels the user dragged closed. Sizes are resolved against the shared
//! [`Resize`](super::Resize) state read from the [`Frame`](crate::shell::kit::Frame).

use crate::motion::{MotionSettings, Sprung};
use crate::room::Room;
use crate::shell::overrides::RegionOverride;
use crate::shell::{
    BehaviorMap, Panel, PanelSpring, Region, RegionBehavior, RegionOverrides, RegionResizer,
};
use gpui::{App, Pixels, px};
use std::collections::{BTreeMap, BTreeSet};

use super::resize::SIDE_REGION_MIN_SIZE;
use crate::shell::kit::capability::{Animated, ScreenAware, ScreenParts};
use crate::shell::kit::frame::Frame;

mod layout;
mod render;

/// Width restored when a drag-hidden side panel is toggled back on.
pub const SIDE_TOGGLE_RESTORE_SIZE: Pixels = px(151.0);

/// Left and Right panels, plus the Center and Floating panels a screen may set.
pub struct Sides {
    /// Shell-level content registered through [`Sides::region`].
    defaults: BTreeMap<Region, Panel>,
    /// Effective content for the active screen: defaults plus overrides.
    regions: BTreeMap<Region, Panel>,
    /// Overrides supplied by the active screen.
    overrides: RegionOverrides,
    behaviors: BehaviorMap,
    spring: PanelSpring,
    springs: BTreeMap<Region, Sprung>,
    /// Left/Right regions currently using the adaptive default behavior.
    adaptive: BTreeSet<Region>,
    /// Side regions hidden because the user dragged below the real minimum.
    hidden_by_drag: BTreeSet<Region>,
    scroll: bool,
}

impl Default for Sides {
    fn default() -> Self {
        Self::adaptive()
    }
}

impl Sides {
    /// Ordinary Left and Right panels use the adaptive width rules: hidden
    /// when Narrow, capped at 200px when Regular, and restored to their last
    /// expanded size when Wide or Spacious.
    pub fn adaptive() -> Self {
        Self {
            defaults: BTreeMap::new(),
            regions: BTreeMap::new(),
            overrides: RegionOverrides::new(),
            behaviors: BehaviorMap::new(),
            spring: PanelSpring::default(),
            springs: BTreeMap::new(),
            adaptive: BTreeSet::from([Region::Left, Region::Right]),
            hidden_by_drag: BTreeSet::new(),
            scroll: true,
        }
    }

    /// Whether each panel scrolls on its own. On by default.
    pub fn scroll(mut self, scroll: bool) -> Self {
        self.scroll = scroll;
        self
    }

    /// Configures the open and close spring.
    pub fn spring(mut self, stiffness: f32, damping: f32) -> Self {
        self.spring = PanelSpring::new(stiffness, damping);
        self
    }

    /// Configures the spring from a [`PanelSpring`] value.
    pub fn spring_config(mut self, spring: PanelSpring) -> Self {
        self.spring = spring;
        self
    }

    /// Replaces the behavior map. Left/Right entries opt those regions out of
    /// the adaptive default.
    pub fn behaviors(mut self, behaviors: BehaviorMap) -> Self {
        for region in [Region::Left, Region::Right] {
            if behaviors.declares(region) {
                self.adaptive.remove(&region);
            }
        }
        self.behaviors = behaviors;
        self
    }

    /// Declares one behavior entry.
    pub fn behavior(mut self, region: Region, room: Room, behavior: RegionBehavior) -> Self {
        if region.is_horizontal() {
            self.adaptive.remove(&region);
        }
        self.behaviors.set(region, room, behavior);
        self
    }

    /// Registers the shell-level default `panel` for `region`.
    pub fn region(mut self, region: Region, panel: impl Into<Panel>) -> Self {
        self.set_region(region, panel);
        self
    }

    /// Registers the shell-level default `panel` for `region`.
    pub fn set_region(&mut self, region: Region, panel: impl Into<Panel>) {
        self.defaults.insert(region, panel.into());
        self.rebuild();
    }

    /// Removes shell-level default content for `region`.
    pub fn remove_region(&mut self, region: Region) -> Option<Panel> {
        let removed = self.defaults.remove(&region);
        self.rebuild();
        removed
    }

    /// Effective panel for the active screen.
    pub fn panel(&self, region: Region) -> Option<&Panel> {
        self.regions.get(&region)
    }

    /// Effective panel for the active screen, mutably.
    pub fn panel_mut(&mut self, region: Region) -> Option<&mut Panel> {
        self.regions.get_mut(&region)
    }

    /// Shell-level default panel, ignoring screen overrides.
    pub fn default_panel(&self, region: Region) -> Option<&Panel> {
        self.defaults.get(&region)
    }

    /// True when shell-level default content exists for `region`.
    pub fn has_default_region(&self, region: Region) -> bool {
        self.defaults.contains_key(&region)
    }

    /// True when `region` has effective content.
    pub fn has_panel(&self, region: Region) -> bool {
        self.regions.contains_key(&region)
    }

    /// True when the shell default or the screen supplies a Left panel. The
    /// nav then gives way.
    pub fn user_left_supplied(&self) -> bool {
        self.defaults.contains_key(&Region::Left) || self.overrides.contains(Region::Left)
    }

    /// The behavior map.
    pub fn behavior_map(&self) -> &BehaviorMap {
        &self.behaviors
    }

    /// True when `region` uses the adaptive default behavior.
    pub fn is_adaptive(&self, region: Region) -> bool {
        self.adaptive.contains(&region) && region.is_horizontal()
    }

    /// True when the user dragged `region` below the real minimum.
    pub fn hidden_by_drag(&self, region: Region) -> bool {
        self.hidden_by_drag.contains(&region)
    }

    /// Open state of the shell-level default panel, the one that is saved.
    /// `None` when the shell has no default for `region`.
    pub fn default_open(&self, region: Region) -> Option<bool> {
        self.defaults.get(&region).map(Panel::is_open)
    }

    /// Applies a saved open state before the first frame, so the spring starts
    /// at its target. A screen override keeps its own state.
    pub fn restore_open(&mut self, region: Region, open: bool) {
        if let Some(panel) = self.defaults.get_mut(&region) {
            panel.set_open(open);
        }
        if !self.overrides.contains(region) {
            if let Some(panel) = self.regions.get_mut(&region) {
                panel.set_open(open);
            }
        }
    }

    /// Applies a saved drag-hidden state. Only adaptive side regions have one.
    pub fn restore_hidden_by_drag(&mut self, region: Region, hidden: bool) {
        if !self.is_adaptive(region) {
            return;
        }
        if hidden {
            self.hidden_by_drag.insert(region);
        } else {
            self.hidden_by_drag.remove(&region);
        }
    }

    /// The view of the Center panel, when a screen set one.
    pub fn center_view(&self) -> Option<gpui::AnyView> {
        self.regions
            .get(&Region::Center)
            .map(|panel| panel.view().clone())
    }

    /// The open spring of `region`, for tests and diagnostics.
    pub fn spring_state(&self, region: Region) -> Option<&Sprung> {
        self.springs.get(&region)
    }

    /// Applies a dragged size to `region`, clamped to the shell-level limits.
    ///
    /// Returns the stored size, or `None` when the region has no effective
    /// resizable panel. `nav_left` is true when the nav owns the Left region.
    pub fn resize_region(
        &mut self,
        resizer: &mut RegionResizer,
        nav_left: bool,
        region: Region,
        size: Pixels,
    ) -> Option<Pixels> {
        if region == Region::Left && nav_left {
            return resizer.resize_region(region, size);
        }
        self.regions.get(&region)?;
        if self.is_adaptive(region) {
            if size < SIDE_REGION_MIN_SIZE {
                self.hidden_by_drag.insert(region);
                return Some(size);
            }
            self.hidden_by_drag.remove(&region);
        }
        resizer.resize_region(region, size)
    }

    /// Sets a region's open state.
    ///
    /// When the region inherits the shell default, the default's open state is
    /// updated too so it persists across screens. An override panel keeps its
    /// own state for the active screen only.
    pub fn set_panel_open(&mut self, resizer: &mut RegionResizer, region: Region, open: bool) {
        if open && region.is_horizontal() && self.hidden_by_drag.remove(&region) {
            let _ = resizer.resize_region(region, SIDE_TOGGLE_RESTORE_SIZE);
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
    pub fn toggle_panel(&mut self, resizer: &mut RegionResizer, region: Region) -> bool {
        let open = match self.regions.get(&region) {
            Some(panel) => {
                let effectively_open = panel.is_open()
                    && !(self.adaptive.contains(&region) && self.hidden_by_drag.contains(&region));
                !effectively_open
            }
            None => return false,
        };
        self.set_panel_open(resizer, region, open);
        open
    }

    fn rebuild(&mut self) {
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

    fn open_target(panel: &Panel) -> f32 {
        if panel.is_open() { 1.0 } else { 0.0 }
    }

    fn open_factor(&self, region: Region) -> f32 {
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

    /// Advances the springs by `dt` seconds.
    pub fn advance_springs(&mut self, dt: f32, settings: MotionSettings) {
        let spring_config = self.spring;
        for region in Region::ALL {
            let Some(panel) = self.regions.get(&region) else {
                continue;
            };
            let target = Self::open_target(panel);

            let spring = self.springs.entry(region).or_insert_with(|| {
                Sprung::with_config(
                    target,
                    target,
                    spring_config.stiffness,
                    spring_config.damping,
                    0.01,
                )
            });
            spring.stiffness = spring_config.stiffness;
            spring.damping = spring_config.damping;
            spring.target = target;
            spring.follow_with(dt, settings.pace, settings.reduce_motion);
        }
    }
}

impl Animated for Sides {
    fn update(&mut self, frame: &Frame, _cx: &App) {
        self.advance_springs(frame.dt, frame.motion);
    }

    fn pending(&self) -> bool {
        self.springs.iter().any(|(region, spring)| {
            let Some(panel) = self.regions.get(region) else {
                return false;
            };
            spring.target == Self::open_target(panel) && !spring.resting()
        })
    }
}

impl ScreenAware for Sides {
    fn apply_screen(&mut self, screen: ScreenParts, _cx: &mut App) {
        let Some(overrides) = screen.regions else {
            return;
        };
        self.overrides = overrides;
        // Springs belong to the previously active screen's effective panels.
        // Rebuild from the new effective panels so no stale open factor leaks
        // across a screen or shell change.
        self.springs.clear();
        self.rebuild();
    }
}
