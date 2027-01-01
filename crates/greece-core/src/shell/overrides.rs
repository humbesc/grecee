//! Per-screen region content layered over shell-level defaults.
//!
//! A shell declares its default region content once. A screen can then replace
//! or hide individual regions without changing the shell for other screens.

use super::{Panel, Region};
use std::collections::BTreeMap;

/// Per-screen replacements and removals for shell region defaults.
///
/// [`RegionOverrides::new`] inherits every shell-level region default. Use
/// [`RegionOverrides::set`] to replace one region for the current screen and
/// [`RegionOverrides::hide`] to suppress the shell default for that region.
/// Regions absent from the overrides keep inheriting the shell default.
///
/// Overrides are returned by [`Screen::shell_regions`](crate::Screen::shell_regions).
/// The framework calls that method once when the screen is first created and
/// caches the result, so panel entities created with `cx.new` are reused when
/// navigation returns to the screen.
#[derive(Clone, Default)]
pub struct RegionOverrides {
    entries: BTreeMap<Region, RegionOverride>,
}

/// Internal representation of one region override.
#[derive(Clone)]
pub(crate) enum RegionOverride {
    /// Replace the shell default with this panel.
    Panel(Panel),
    /// Suppress the shell default for the active screen.
    Hidden,
}

impl RegionOverrides {
    /// Creates overrides that inherit every shell-level region default.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces `region` with `panel` for the current screen.
    pub fn set(mut self, region: Region, panel: impl Into<Panel>) -> Self {
        self.set_region(region, panel);
        self
    }

    /// Replaces `region` with `panel` without consuming the overrides.
    pub fn set_region(&mut self, region: Region, panel: impl Into<Panel>) {
        self.entries
            .insert(region, RegionOverride::Panel(panel.into()));
    }

    /// Suppresses the shell default for `region` on the current screen.
    pub fn hide(mut self, region: Region) -> Self {
        self.hide_region(region);
        self
    }

    /// Suppresses the shell default for `region` without consuming the
    /// overrides.
    pub fn hide_region(&mut self, region: Region) {
        self.entries.insert(region, RegionOverride::Hidden);
    }

    /// True when no region is replaced or hidden.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of regions replaced or hidden.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when `region` has an explicit replacement or is hidden.
    pub fn contains(&self, region: Region) -> bool {
        self.entries.contains_key(&region)
    }

    pub(crate) fn get(&self, region: Region) -> Option<&RegionOverride> {
        self.entries.get(&region)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::Panel;
    use gpui::{AppContext, Render, TestAppContext, Window, div};

    struct Marker;

    impl Render for Marker {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn overrides_replace_hide_and_inherit(cx: &mut TestAppContext) {
        let panel = cx.update(|cx| Panel::new(cx.new(|_| Marker)));
        let overrides = RegionOverrides::new()
            .set(Region::Left, panel)
            .hide(Region::Right);

        assert_eq!(overrides.len(), 2);
        assert!(overrides.contains(Region::Left));
        assert!(overrides.contains(Region::Right));
        assert!(!overrides.contains(Region::Center));
        assert!(matches!(
            overrides.get(Region::Left),
            Some(RegionOverride::Panel(_))
        ));
        assert!(matches!(
            overrides.get(Region::Right),
            Some(RegionOverride::Hidden)
        ));
        assert!(overrides.get(Region::Center).is_none());
    }

    #[test]
    fn new_overrides_inherit_all_defaults() {
        let overrides = RegionOverrides::new();
        assert!(overrides.is_empty());
        assert_eq!(overrides.len(), 0);
    }
}
