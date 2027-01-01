//! Grouped navigation bar.
//!
//! Single responsibility: list navigation destinations in groups and report
//! which one the user picks. The active id stays with the caller (controlled).
//!
//! Layer: `surface` with the `sidebar*` tokens; the list scrolls in a
//! [`ScrollArea`]. It is expanded (icon and label) or collapsed to an icon
//! rail. States: default, hover, pressed, focus-visible, active.
//!
//! Keyboard: Tab enters the bar, Up and Down move between items, Enter or
//! Space activates the focused item.
//!
//! ```ignore
//! NavBar::new(vec![NavBarItem::new(0, "nav-home", "icons/home.svg")])
//!     .active(Some(0))
//!     .on_activate(|id, _window, _cx| { /* go to `id` */ })
//! ```

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Hsla, Role, Window, div, px};

use crate::interactive::{Interaction, interactive};

use crate::components::{Icon, IconSource, ScrollArea};
use crate::msg::Msg;
use crate::theme::ThemeContextExt as _;

/// One navigation destination.
#[derive(Clone)]
pub struct NavBarItem {
    id: usize,
    label: Msg,
    icon: Option<IconSource>,
    group: Option<Msg>,
}

impl NavBarItem {
    /// Creates a destination with an icon.
    pub fn new(id: usize, label: impl Into<Msg>, icon: impl Into<IconSource>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: Some(icon.into()),
            group: None,
        }
    }

    /// Creates a destination without an icon.
    pub fn without_icon(id: usize, label: impl Into<Msg>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: None,
            group: None,
        }
    }

    /// Assigns this item to a group heading.
    pub fn group(mut self, group: impl Into<Msg>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Stable item id passed to the activation callback.
    pub fn id(&self) -> usize {
        self.id
    }

    /// Visible label.
    pub fn label(&self) -> &Msg {
        &self.label
    }

    /// Optional icon.
    pub fn icon(&self) -> Option<&IconSource> {
        self.icon.as_ref()
    }

    /// Optional group heading.
    pub fn group_label(&self) -> Option<&Msg> {
        self.group.as_ref()
    }
}

/// A group of navigation destinations.
#[derive(Clone)]
pub struct NavBarGroup {
    label: Option<Msg>,
    items: Vec<NavBarItem>,
}

impl NavBarGroup {
    /// Creates a group with an optional heading.
    pub fn new(label: Option<impl Into<Msg>>, items: Vec<NavBarItem>) -> Self {
        Self {
            label: label.map(Into::into),
            items,
        }
    }

    /// Group heading, if any.
    pub fn label(&self) -> Option<&Msg> {
        self.label.as_ref()
    }

    /// Items in route-registration order.
    pub fn items(&self) -> &[NavBarItem] {
        &self.items
    }
}

/// A vertical navigation bar with expanded and 64px collapsed modes.
#[derive(IntoElement)]
pub struct NavBar {
    groups: Vec<NavBarGroup>,
    active: Option<usize>,
    collapsed: bool,
    on_activate: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
}

impl NavBar {
    /// Creates a nav bar from a flat item list.
    ///
    /// Groups are ordered by first appearance and items keep their relative
    /// order within each group.
    pub fn new(items: Vec<NavBarItem>) -> Self {
        Self {
            groups: group_items(items),
            active: None,
            collapsed: false,
            on_activate: None,
        }
    }

    /// Creates a nav bar from already grouped items.
    pub fn from_groups(groups: Vec<NavBarGroup>) -> Self {
        Self {
            groups,
            active: None,
            collapsed: false,
            on_activate: None,
        }
    }

    /// Sets the active item id.
    pub fn active(mut self, active: Option<usize>) -> Self {
        self.active = active;
        self
    }

    /// Switches between the expanded mode and the 64px icon rail.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Registers the activation callback. The id is the item's stable id.
    pub fn on_activate(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(handler));
        self
    }
}

fn group_items(items: Vec<NavBarItem>) -> Vec<NavBarGroup> {
    let mut groups: Vec<NavBarGroup> = Vec::new();
    for item in items {
        if !groups
            .iter()
            .any(|group| group.label.as_ref() == item.group.as_ref())
        {
            groups.push(NavBarGroup {
                label: item.group.clone(),
                items: Vec::new(),
            });
        }
        groups
            .iter_mut()
            .find(|group| group.label.as_ref() == item.group.as_ref())
            .expect("group was just inserted")
            .items
            .push(item);
    }
    groups
}

fn fallback_icon(label: &str, color: Hsla, cx: &App) -> impl IntoElement {
    let metrics = &cx.theme().metrics;
    let initial = label
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(metrics.icon_size_md))
        .rounded_full()
        .bg(color.alpha(FALLBACK_ICON_ALPHA))
        .text_color(color)
        .text_size(px(metrics.font_size_xs))
        .child(initial)
}

/// Opacity of the wash behind the letter shown when an item has no icon.
const FALLBACK_ICON_ALPHA: f32 = 0.18;

impl RenderOnce for NavBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let metrics = &theme.metrics;
        let collapsed = self.collapsed;
        let active = self.active;
        let on_activate = self.on_activate;
        let mut list = div().flex().flex_col();

        for group in self.groups {
            if !collapsed && let Some(label) = group.label {
                list = list.child(
                    div()
                        .px(px(metrics.spacing_3))
                        .pt(px(metrics.spacing_3))
                        .pb(px(metrics.spacing_1))
                        .text_size(px(metrics.font_size_xs))
                        .text_color(theme.text_secondary)
                        .child(label.resolve()),
                );
            }

            for item in group.items {
                let is_active = active == Some(item.id);
                let label = item.label.resolve();
                let item_id = item.id;
                let mut row = interactive(
                    div()
                        .debug_selector(|| format!("greece-nav-item-{item_id}"))
                        .flex()
                        .flex_none()
                        .items_center()
                        .min_h(px(metrics.row_height_md))
                        .rounded(px(metrics.radius_sm))
                        .border(px(metrics.border_width))
                        .border_color(gpui::transparent_black())
                        .cursor_pointer()
                        .text_size(px(metrics.font_size_md)),
                    Interaction {
                        id: format!("greece-nav-item-{item_id}").into(),
                        role: Role::Button,
                        label: label.clone(),
                        disabled: false,
                        focus: None,
                        focusable: true,
                    },
                )
                .aria_selected(is_active)
                .focus_visible(|s| s.border_color(theme.border_focused))
                .on_key_down(|event, window, cx| {
                    match event.keystroke.key.as_str() {
                        "down" => {
                            window.focus_next(cx);
                            cx.stop_propagation();
                        }
                        "up" => {
                            window.focus_prev(cx);
                            cx.stop_propagation();
                        }
                        _ => {}
                    }
                });
                row = if collapsed {
                    row.justify_center().px(px(metrics.spacing_2))
                } else {
                    row.flex_row()
                        .gap(px(metrics.spacing_3))
                        .px(px(metrics.spacing_3))
                };
                row = if is_active {
                    row.bg(theme.sidebar_accent).text_color(theme.text_primary)
                } else {
                    row.text_color(theme.text_secondary)
                        .hover(|s| s.bg(theme.row_hover).text_color(theme.text_primary))
                        .active(|s| s.bg(theme.row_active))
                };
                if let Some(on_activate) = on_activate.clone() {
                    row = row.on_click(move |_, window, cx| on_activate(item_id, window, cx));
                }

                let icon_color = if is_active {
                    theme.accent
                } else {
                    theme.text_secondary
                };
                let icon_size = px(metrics.icon_size_lg);
                let icon_element = match item.icon {
                    Some(IconSource::SvgPath(path)) if !path.is_empty() => Icon::new(path)
                        .size(icon_size)
                        .color(icon_color)
                        .into_any_element(),
                    Some(source @ IconSource::Image(_)) => Icon::new(source)
                        .size(icon_size)
                        .color(icon_color)
                        .into_any_element(),
                    _ => fallback_icon(&label, icon_color, cx).into_any_element(),
                };
                row = row.child(icon_element);
                if !collapsed {
                    row = row.child(label);
                }
                list = list.child(row);
            }
        }

        let mut nav = div()
            .id("greece-nav-bar")
            .debug_selector(|| "greece-nav-bar".to_string())
            .accessibility_id("greece-nav-bar")
            .role(Role::Navigation)
            .aria_label(Msg::key("greece-navbar-label").resolve())
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .overflow_hidden()
            .bg(theme.sidebar)
            .border_r(px(metrics.border_width))
            .border_color(theme.sidebar_border)
            .text_color(theme.text_primary);
        nav = if collapsed {
            nav.w(px(
                metrics.icon_size_lg + (metrics.spacing_3 + metrics.spacing_2) * 2.0
            ))
        } else {
            nav.w_full()
        };
        nav.child(ScrollArea::new("greece-nav-scroll").size_full().child(list))
    }
}

/// Convenience constructor for a nav bar from a flat item list.
pub fn nav_bar(items: Vec<NavBarItem>) -> NavBar {
    NavBar::new(items)
}
