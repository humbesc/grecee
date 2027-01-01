//! Grouped navigation bar primitive.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Hsla, Role, SharedString, Window, div, px};

use crate::theme::ThemeContextExt as _;

use crate::components::{Icon, IconSource};

/// One navigation destination.
#[derive(Clone)]
pub struct NavBarItem {
    id: usize,
    label: SharedString,
    icon: Option<IconSource>,
    group: Option<SharedString>,
}

impl NavBarItem {
    /// Creates a destination with an icon.
    pub fn new(id: usize, label: impl Into<SharedString>, icon: impl Into<IconSource>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: Some(icon.into()),
            group: None,
        }
    }

    /// Creates a destination without an icon.
    pub fn without_icon(id: usize, label: impl Into<SharedString>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: None,
            group: None,
        }
    }

    /// Assigns this item to a group heading.
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Stable item id passed to the activation callback.
    pub fn id(&self) -> usize {
        self.id
    }

    /// Visible label.
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// Optional icon.
    pub fn icon(&self) -> Option<&IconSource> {
        self.icon.as_ref()
    }

    /// Optional group heading.
    pub fn group_label(&self) -> Option<&SharedString> {
        self.group.as_ref()
    }
}

/// A group of navigation destinations.
#[derive(Clone)]
pub struct NavBarGroup {
    label: Option<SharedString>,
    items: Vec<NavBarItem>,
}

impl NavBarGroup {
    /// Creates a group with an optional heading.
    pub fn new(label: Option<impl Into<SharedString>>, items: Vec<NavBarItem>) -> Self {
        Self {
            label: label.map(Into::into),
            items,
        }
    }

    /// Group heading, if any.
    pub fn label(&self) -> Option<&SharedString> {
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

fn fallback_icon(label: &str, color: Hsla) -> impl IntoElement {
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
        .size(px(22.0))
        .rounded_full()
        .bg(color.alpha(0.18))
        .text_color(color)
        .text_size(px(12.0))
        .child(initial)
}

impl RenderOnce for NavBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let collapsed = self.collapsed;
        let active = self.active;
        let on_activate = self.on_activate;
        let mut nav = div()
            .id("greece-nav-bar")
            .debug_selector(|| "greece-nav-bar".to_string())
            .accessibility_id("greece-nav-bar")
            .role(Role::List)
            .aria_label("Navigation")
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .overflow_hidden()
            .bg(theme.surface)
            .text_color(theme.text_primary);
        nav = if collapsed {
            nav.w(px(64.0))
        } else {
            nav.w_full()
        };

        for group in self.groups {
            if !collapsed {
                if let Some(label) = group.label {
                    nav = nav.child(
                        div()
                            .px(px(12.0))
                            .pt(px(12.0))
                            .pb(px(4.0))
                            .text_size(px(11.0))
                            .text_color(theme.text_secondary)
                            .child(label),
                    );
                }
            }

            for item in group.items {
                let is_active = active == Some(item.id);
                let icon = item.icon.clone();
                let label = item.label.clone();
                let activation = on_activate.clone();
                let item_id = item.id;
                let mut row = div()
                    .id(SharedString::from(format!("greece-nav-item-{item_id}")))
                    .debug_selector(|| format!("greece-nav-item-{item_id}"))
                    .accessibility_id(format!("greece-nav-item-{item_id}"))
                    .role(Role::Button)
                    .aria_label(label.clone())
                    .aria_selected(is_active)
                    .focusable()
                    .tab_stop(true)
                    .flex()
                    .flex_none()
                    .items_center()
                    .min_h(px(38.0))
                    .cursor_pointer()
                    .text_size(px(14.0));
                row = if collapsed {
                    row.justify_center().px(px(8.0))
                } else {
                    row.flex_row().gap(px(10.0)).px(px(12.0))
                };
                if is_active {
                    row = row.bg(theme.accent).text_color(theme.accent_foreground);
                } else {
                    row = row.hover(|style| style.bg(theme.surface_hover));
                }
                if let Some(on_activate) = activation {
                    row = row.on_click(move |_, window, cx| {
                        on_activate(item_id, window, cx);
                    });
                }

                let icon_color = if is_active {
                    theme.accent_foreground
                } else {
                    theme.text_primary
                };
                let icon_element = match icon {
                    Some(IconSource::SvgPath(path)) if !path.is_empty() => Icon::new(path)
                        .size(px(20.0))
                        .color(icon_color)
                        .into_any_element(),
                    Some(source @ IconSource::Image(_)) => Icon::new(source)
                        .size(px(20.0))
                        .color(icon_color)
                        .into_any_element(),
                    _ => fallback_icon(label.as_ref(), icon_color).into_any_element(),
                };
                row = row.child(icon_element);
                if !collapsed {
                    row = row.child(label);
                }
                nav = nav.child(row);
            }
        }

        nav
    }
}

/// Convenience constructor for a nav bar from a flat item list.
pub fn nav_bar(items: Vec<NavBarItem>) -> NavBar {
    NavBar::new(items)
}
