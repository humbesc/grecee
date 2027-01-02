//! The nav module: metadata-driven navigation (rail, expanded, hover overlay).

use crate::nav::{NavBarModel, NavBarRenderer, NavRegistry};
use crate::room::AppWidth;
use crate::routing::{self, RouteKey, RouterHandle};
use crate::shell::{Region, RegionBehavior};
use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, Pixels,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use greece_ui::ThemeContextExt;
use std::collections::BTreeSet;
use std::rc::Rc;

use super::Resize;
use crate::shell::kit::capability::{Animated, Measured, Rendered};
use crate::shell::kit::frame::{Frame, NavFacts};

/// Width of the collapsed nav rail at [`AppWidth::Narrow`].
pub const NAV_RAIL_WIDTH: Pixels = px(64.0);
/// Expanded nav width at [`AppWidth::Regular`] and the default restored width.
pub const NAV_EXPANDED_WIDTH: Pixels = px(200.0);

/// Navigation built from the registered screens' nav metadata.
///
/// At Narrow it is a rail that expands over the content while hovered. At
/// Regular it is expanded. At Wide and up it is resizable. It takes the Left
/// region unless the shell or the screen supplies a Left panel.
pub struct Nav {
    enabled: bool,
    visible: bool,
    hovered: bool,
    rail: Pixels,
    expanded: Pixels,
    renderer: Option<NavBarRenderer>,
    /// Labels of the folded groups. Labels, not positions: a position changes
    /// when a screen is added, a label does not (8.7).
    folded: BTreeSet<String>,
}

impl Default for Nav {
    fn default() -> Self {
        Self::from_metadata()
    }
}

impl Nav {
    /// Navigation drawn from the registered nav metadata.
    pub fn from_metadata() -> Self {
        Self {
            enabled: true,
            visible: false,
            hovered: false,
            rail: NAV_RAIL_WIDTH,
            expanded: NAV_EXPANDED_WIDTH,
            renderer: None,
            folded: BTreeSet::new(),
        }
    }

    /// The labels of the folded groups, sorted.
    pub fn folded_labels(&self) -> Vec<String> {
        self.folded.iter().cloned().collect()
    }

    /// True when the group called `label` is folded.
    pub fn is_folded(&self, label: &str) -> bool {
        self.folded.contains(label)
    }

    /// Folds or unfolds the group called `label`.
    pub fn set_folded(&mut self, label: &str, folded: bool) {
        if folded {
            self.folded.insert(label.to_owned());
        } else {
            self.folded.remove(label);
        }
    }

    /// Positions of the folded groups among `labels`, for the controlled
    /// `NavBar`. A saved label no group has is skipped.
    pub fn folded_indices<'a>(&self, labels: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
        labels
            .into_iter()
            .enumerate()
            .filter(|(_, label)| self.folded.contains(*label))
            .map(|(index, _)| index)
            .collect()
    }

    /// Applies saved labels before the first frame.
    pub(super) fn restore_folded(&mut self, labels: Vec<String>) {
        self.folded = labels.into_iter().collect();
    }

    /// Enables or disables the nav.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws with `renderer` instead of the app's registered one.
    pub fn renderer(mut self, renderer: NavBarRenderer) -> Self {
        self.renderer = Some(renderer);
        self
    }

    /// Sets the rail and expanded widths.
    pub fn widths(mut self, rail: Pixels, expanded: Pixels) -> Self {
        self.rail = rail;
        self.expanded = expanded;
        self
    }

    /// True when the nav is enabled.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Enables or disables the nav.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// True while the nav is hovered.
    pub fn is_hovered(&self) -> bool {
        self.hovered
    }

    /// Sets the hover state.
    pub fn set_hovered(&mut self, hovered: bool) {
        self.hovered = hovered;
    }

    /// Refreshes visibility from the nav registry. `user_left` is true when a
    /// Left panel exists, which makes the nav give way.
    pub fn sync(&mut self, cx: &App, user_left: bool, app_width: AppWidth) {
        let has_entries = cx
            .try_global::<NavRegistry>()
            .is_some_and(|registry| !registry.is_empty());
        self.visible = self.enabled && has_entries && !user_left;
        if app_width.classic() != AppWidth::Narrow {
            self.hovered = false;
        }
    }

    /// True when the nav owns the Left region. `user_left` is the live answer
    /// for "does a Left panel exist".
    pub fn active(&self, user_left: bool) -> bool {
        self.enabled && self.visible && !user_left
    }

    fn inline_size(&self, app_width: AppWidth, resize: &Resize) -> Pixels {
        match app_width.classic() {
            AppWidth::Narrow => self.rail,
            AppWidth::Regular => self.expanded,
            _ => resize
                .resizer()
                .resolved_inline_size(Region::Left, self.expanded),
        }
    }

    /// What the nav claims at `app_width`. Inactive navs claim nothing.
    pub fn facts(&self, active: bool, app_width: AppWidth, resize: &Resize) -> NavFacts {
        if !active {
            return NavFacts::INACTIVE;
        }
        let behavior = match app_width.classic() {
            AppWidth::Narrow => RegionBehavior::Collapsed(self.rail),
            AppWidth::Regular => RegionBehavior::Collapsed(self.expanded),
            _ => RegionBehavior::Visible,
        };
        NavFacts {
            active: true,
            size: self.inline_size(app_width, resize),
            behavior,
            flexible: app_width.classic().at_least(AppWidth::Wide),
            rail: self.rail,
        }
    }

    fn render_fallback(model: NavBarModel, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let nav = div()
            .id("greece-nav-fallback")
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(theme.sidebar)
            .text_color(theme.text_primary);
        let mut entries = div().flex().flex_col().w_full();
        for group in model.groups.iter() {
            if !model.collapsed {
                if let Some(label) = group.label.as_ref() {
                    entries = entries.child(
                        div()
                            .px(px(12.0))
                            .py(px(6.0))
                            .text_size(px(11.0))
                            .child(label.clone()),
                    );
                }
            }
            for entry in group.entries.iter() {
                let active = model.active == Some(entry.key);
                let label = if model.collapsed {
                    entry
                        .label
                        .chars()
                        .next()
                        .map(|ch| ch.to_string())
                        .unwrap_or_else(|| "?".to_string())
                } else {
                    entry.label.to_string()
                };
                let on_navigate = model.on_navigate.clone();
                let key = entry.key;
                let mut item = div()
                    .id(gpui::SharedString::from(format!(
                        "greece-nav-fallback-{}-{}",
                        key.variant_index(),
                        entry.label
                    )))
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_h(px(36.0))
                    .px(px(12.0))
                    .cursor_pointer()
                    .on_click(move |_, window, cx| on_navigate(key, window, cx))
                    .child(label);
                if active {
                    item = item.bg(theme.sidebar_accent);
                }
                entries = entries.child(item);
            }
        }
        nav.child(
            greece_ui::ScrollArea::new("greece-scroll-nav")
                .keyboard(false)
                .size_full()
                .child(entries),
        )
        .into_any_element()
    }

    fn render_content(
        &self,
        frame: &Frame,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let registry = cx.try_global::<NavRegistry>()?.clone();
        let active = cx
            .try_global::<RouterHandle>()
            .and_then(|handle| handle.entity().read(cx).current_key());
        let collapsed = frame.app_width.classic() == AppWidth::Narrow && !self.hovered;
        let navigation_registry = registry.clone();
        let on_navigate: Rc<dyn Fn(RouteKey, &mut Window, &mut App)> =
            Rc::new(move |key, _, cx| {
                if let Some(route) = navigation_registry
                    .entry(key)
                    .and_then(|entry| entry.route())
                {
                    let _ = routing::navigate_boxed(route, cx);
                }
            });
        let model = NavBarModel {
            groups: registry.groups().to_vec(),
            active,
            collapsed,
            on_navigate,
        };
        let renderer = self
            .renderer
            .clone()
            .or_else(|| cx.try_global::<NavBarRenderer>().cloned());
        Some(match renderer {
            Some(renderer) => renderer.render(model, window, cx),
            None => Self::render_fallback(model, cx),
        })
    }
}

impl Measured for Nav {
    fn insets(&self, frame: &Frame) -> gpui::Edges<Pixels> {
        gpui::Edges {
            left: frame.nav.size,
            ..Default::default()
        }
    }
}

impl Animated for Nav {
    fn update(&mut self, frame: &Frame, _cx: &App) {
        if frame.app_width.classic() != AppWidth::Narrow {
            self.hovered = false;
        }
    }

    fn pending(&self) -> bool {
        false
    }
}

impl Rendered for Nav {
    fn render(&mut self, frame: &Frame, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        if !frame.nav.active {
            return None;
        }
        let nav = self.render_content(frame, window, cx)?;
        let width = frame.nav.size;
        let updater = frame.updater.clone();
        let mut wrapper = div()
            .id("greece-nav-region")
            .debug_selector(|| "greece-nav-region".to_string())
            .relative()
            .flex()
            .flex_row()
            .flex_none()
            .w(width)
            .h_full()
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_hover(move |hovered, _, cx| {
                let hovered = *hovered;
                let updater = updater.clone();
                cx.defer(move |cx| {
                    updater.update(cx, |modules| {
                        let changed = modules
                            .nav
                            .as_mut()
                            .is_some_and(|nav| nav.is_hovered() != hovered);
                        if changed {
                            if let Some(nav) = modules.nav.as_mut() {
                                nav.set_hovered(hovered);
                            }
                        }
                        ((), changed)
                    });
                });
            });
        if frame.app_width.classic() == AppWidth::Narrow && self.hovered {
            wrapper = wrapper.child(
                div()
                    .debug_selector(|| "greece-nav-expanded-overlay".to_string())
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(self.expanded)
                    .child(nav),
            );
        } else {
            wrapper = wrapper.child(nav);
        }
        if frame.nav.flexible && frame.resizer().is_resizable(Region::Left) {
            if let Some(handle) = frame
                .resize
                .drag_handle(Region::Left, width, frame.updater, cx)
            {
                wrapper = wrapper.child(handle);
            }
        }
        Some(wrapper.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inactive_nav_claims_nothing() {
        let facts = Nav::from_metadata().facts(false, AppWidth::Wide, &Resize::new());
        assert_eq!(facts, NavFacts::INACTIVE);
    }

    #[test]
    fn size_follows_the_width_class() {
        let nav = Nav::from_metadata();
        let resize = Resize::new();
        let rail = nav.facts(true, AppWidth::Narrow, &resize);
        assert_eq!(rail.size, NAV_RAIL_WIDTH);
        assert!(!rail.flexible);
        let regular = nav.facts(true, AppWidth::Regular, &resize);
        assert_eq!(regular.size, NAV_EXPANDED_WIDTH);
        let wide = nav.facts(true, AppWidth::Wide, &resize);
        assert!(wide.flexible);
        assert_eq!(wide.behavior, RegionBehavior::Visible);
    }

    #[test]
    fn a_user_left_panel_deactivates_the_nav() {
        let mut nav = Nav::from_metadata();
        nav.visible = true;
        assert!(nav.active(false));
        assert!(!nav.active(true));
    }
}
