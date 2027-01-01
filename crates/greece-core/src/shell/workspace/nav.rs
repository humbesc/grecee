//! Nav helpers for [`WorkspaceShell`].

use crate::nav::{NavBarModel, NavBarRenderer, NavRegistry};
use crate::room::AppWidth;
use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, Pixels,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use greece_ui::ThemeContextExt;
use std::rc::Rc;

use super::super::{Region, RegionBehavior};
use super::WorkspaceShell;

/// Width of the collapsed nav rail at [`AppWidth::Narrow`].
pub(super) const NAV_RAIL_WIDTH: Pixels = px(64.0);
/// Expanded nav width at [`AppWidth::Regular`] and the default restored width.
pub(super) const NAV_EXPANDED_WIDTH: Pixels = px(200.0);

impl WorkspaceShell {
    pub(super) fn user_left_supplied(&self) -> bool {
        self.defaults.contains_key(&Region::Left) || self.overrides.contains(Region::Left)
    }

    pub(super) fn nav_active(&self) -> bool {
        self.nav_bar && self.nav_visible && !self.user_left_supplied()
    }

    pub(super) fn nav_inline_size(&self, app_width: AppWidth) -> Pixels {
        match app_width.classic() {
            AppWidth::Narrow => NAV_RAIL_WIDTH,
            AppWidth::Regular => NAV_EXPANDED_WIDTH,
            _ => self
                .resizer
                .resolved_inline_size(Region::Left, NAV_EXPANDED_WIDTH),
        }
    }

    pub(super) fn nav_behavior(&self, app_width: AppWidth) -> RegionBehavior {
        match app_width.classic() {
            AppWidth::Narrow => RegionBehavior::Collapsed(NAV_RAIL_WIDTH),
            AppWidth::Regular => RegionBehavior::Collapsed(NAV_EXPANDED_WIDTH),
            _ => RegionBehavior::Visible,
        }
    }

    fn render_fallback_nav(
        &self,
        model: NavBarModel,
        _window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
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

    fn render_nav(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.nav_active() {
            return None;
        }
        let registry = cx.try_global::<NavRegistry>()?.clone();
        let active = cx
            .try_global::<crate::routing::RouterHandle>()
            .and_then(|handle| handle.entity().read(cx).current_key());
        let collapsed = self.app_width.classic() == AppWidth::Narrow && !self.nav_hovered;
        let navigation_registry = registry.clone();
        let on_navigate: Rc<dyn Fn(crate::routing::RouteKey, &mut Window, &mut App)> =
            Rc::new(move |key, _, cx| {
                if let Some(route) = navigation_registry
                    .entry(key)
                    .and_then(|entry| entry.route())
                {
                    let _ = crate::routing::navigate_boxed(route, cx);
                }
            });
        let model = NavBarModel {
            groups: registry.groups().to_vec(),
            active,
            collapsed,
            on_navigate,
        };
        if let Some(renderer) = cx.try_global::<NavBarRenderer>().cloned() {
            Some(renderer.render(model, window, cx))
        } else {
            Some(self.render_fallback_nav(model, window, cx))
        }
    }

    pub(super) fn render_nav_region(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let nav = self.render_nav(window, cx)?;
        let width = self.nav_inline_size(self.app_width);
        let shell = cx.weak_entity();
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
                let shell = shell.clone();
                cx.defer(move |cx| {
                    let _ = shell.update(cx, |shell, cx| {
                        if shell.nav_hovered != hovered {
                            shell.nav_hovered = hovered;
                            cx.notify();
                        }
                    });
                });
            });
        if self.app_width.classic() == AppWidth::Narrow && self.nav_hovered {
            wrapper = wrapper.child(
                div()
                    .debug_selector(|| "greece-nav-expanded-overlay".to_string())
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(NAV_EXPANDED_WIDTH)
                    .child(nav),
            );
        } else {
            wrapper = wrapper.child(nav);
        }
        if self.resize_handle_visible(Region::Left, self.room) {
            if let Some(handle) = self.render_resize_handle(Region::Left, width, cx) {
                wrapper = wrapper.child(handle);
            }
        }
        Some(wrapper)
    }
}
