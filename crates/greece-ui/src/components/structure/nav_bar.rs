//! Grouped navigation bar.
//!
//! Responsibility: list navigation destinations in groups and report
//! which one the user picks. The active id stays with the caller (controlled).
//!
//! Layer: `surface` with the `sidebar*` tokens; the list scrolls in a
//! [`ScrollArea`]. It is expanded (icon and label) or collapsed to an icon
//! rail. States: default, hover, pressed, focus-visible, active.
//!
//! Keyboard: the bar is one tab stop (a [`Roving`] set: the active item, else
//! the first entry). Up, Down, Home and End move between items, Enter or
//! Space activates the focused item. Tab leaves the bar.
//!
//! Collapsible groups (opt-in): `collapsible_groups(true)` turns each group
//! heading into a button with a disclosure chevron and `aria-expanded`;
//! Enter or Space toggles it and Up and Down still move focus. The state is
//! controlled by the caller: pass the folded group positions to
//! `folded_groups` and update them in `on_group_toggle(index, expanded)`.
//! The icon rail ignores folding. Default is not collapsible.
//!
//! ```ignore
//! NavBar::new(vec![NavBarItem::new(0, "nav-home", "icons/home.svg")])
//!     .active(Some(0))
//!     .on_activate(|id, _window, _cx| { /* go to `id` */ })
//! ```

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, ClickEvent, FocusHandle, Hsla, Role, StyleRefinement, Window, div, px, transparent_black};

use crate::blocks::behavior::RovingStop;
use crate::blocks::prelude::*;
use crate::components::style::StateStyle;

use super::nav_group::{group_heading, roving_keys};

use crate::components::{Icon, IconSource, ScrollArea};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

use super::layout_spring;
use super::nav_group::GroupFold;
use crate::blocks::behavior::BoundsProbe;
use crate::blocks::{Scope, Slot};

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
    fold: GroupFold,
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
            fold: GroupFold::default(),
            on_activate: None,
        }
    }

    /// Creates a nav bar from already grouped items.
    pub fn from_groups(groups: Vec<NavBarGroup>) -> Self {
        Self {
            groups,
            active: None,
            collapsed: false,
            fold: GroupFold::default(),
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

    /// Lets each group heading fold and unfold its items. Off by default.
    pub fn collapsible_groups(mut self, collapsible: bool) -> Self {
        self.fold.collapsible = collapsible;
        self
    }

    /// Positions (in group order) of the groups that are folded. The caller
    /// owns this state; only read when groups are collapsible.
    pub fn folded_groups(mut self, folded: impl IntoIterator<Item = usize>) -> Self {
        self.fold.folded = folded.into_iter().collect();
        self
    }

    /// Called with the group position and its new expanded state when the
    /// user toggles a heading.
    pub fn on_group_toggle(
        mut self,
        handler: impl Fn(usize, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.fold.on_toggle = Some(Rc::new(handler));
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

type Activate = Rc<dyn Fn(usize, &mut Window, &mut App)>;

impl RenderOnce for NavBar {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        // Entries in order: a foldable heading or an item. Each has one handle.
        let shown_heading = |group: &NavBarGroup| {
            !self.collapsed && self.fold.collapsible && group.label.is_some()
        };
        let mut chosen = None;
        let mut len = 0;
        for (index, group) in self.groups.iter().enumerate() {
            len += usize::from(shown_heading(group));
            if self.fold.is_folded(index) && !self.collapsed {
                continue;
            }
            for item in &group.items {
                if self.active == Some(item.id) {
                    chosen = Some(len);
                }
                len += 1;
            }
        }
        let roving = Roving {
            id: "greece-nav-roving".into(),
            len,
            axis: Axis::Vertical,
            mode: RovingMode::Handles,
            edge: Edge::Clamp,
            follow: false,
            typeahead: false,
        };
        let state = roving.state(window, cx);
        let enabled = vec![true; len];
        let handles: Rc<Vec<FocusHandle>> = Rc::new(
            (0..len)
                .filter_map(|p| state.read(cx).handle(p).cloned())
                .enumerate()
                .map(|(p, h)| h.tab_stop(roving.tab_stop(p, chosen, &enabled) == RovingStop::Own))
                .collect(),
        );
        let mut next = 0;
        let mut list = div().flex().flex_col().on_key_down(roving_keys(roving, handles.clone()));
        for (index, group) in std::mem::take(&mut self.groups).into_iter().enumerate() {
            let folded = !self.collapsed && self.fold.is_folded(index);
            if !self.collapsed
                && let Some(label) = group.label.clone()
            {
                let focus = self.fold.collapsible.then(|| {
                    next += 1;
                    handles[next - 1].clone()
                });
                list = list.child(group_heading(label, index, &self.fold, focus, &theme, window, cx));
            }
            if folded {
                continue;
            }
            for item in group.items {
                let is_active = self.active == Some(item.id);
                next += 1;
                list = list.child(item_row(
                    item,
                    is_active,
                    self.collapsed,
                    self.on_activate.clone(),
                    handles[next - 1].clone(),
                    window,
                    cx,
                ));
            }
        }
        // Collapse width (design 6.9): spring between the measured full width and the rail.
        let probe = nav_probe(window, cx);
        let rail = rail_width(cx.theme());
        let expanded = probe.read(cx).expanded;
        let animated = (expanded > 0.0)
            .then(|| {
                let target = if self.collapsed { rail } else { expanded };
                layout_spring::width(&"greece-nav-bar".into(), "width", target, false, window, cx)
            })
            .flatten();
        if animated.is_none() && !self.collapsed {
            let width = probe.read(cx).probe.get().size.width.as_f32();
            if width > rail && width != expanded {
                probe.update(cx, |p, _| p.expanded = width);
            }
        }
        let probe_element = probe.read(cx).probe.element();
        frame(self.collapsed, animated, cx.theme())
            .child(probe_element)
            .child(ScrollArea::new("greece-nav-scroll").size_full().child(list))
    }
}

/// One destination row: icon, and the label unless collapsed.
fn item_row(
    item: NavBarItem,
    is_active: bool,
    collapsed: bool,
    on_activate: Option<Activate>,
    focus: FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let metrics = &theme.metrics;
    let label = item.label.resolve();
    let item_id = item.id;
    let icon_color = if is_active {
        theme.accent
    } else {
        theme.text_secondary
    };
    let icon = item_icon(item.icon, &label, icon_color, cx);
    let mut control = ControlData::new(format!("greece-nav-item-{item_id}"), Role::Button);
    control.focus = Some(focus);
    control.frame.shape = Shape::new(Radius::Sm, Border::Hairline);
    // A row has no surface of its own: clear the level's default fill. The
    // active and hover fills come from the Row level (`RowTint`).
    let mut rest = StyleRefinement::default()
        .bg(transparent_black())
        .border(px(metrics.border_width))
        .min_h(px(metrics.row_height_md))
        .text_size(px(metrics.font_size_md))
        .text_color(if is_active { theme.text_primary } else { theme.text_secondary });
    // The collapsed rail keeps the icon centered: the label cell is empty, so
    // the side padding is the rail's own (spacing_2 plus spacing_3).
    rest = if collapsed {
        rest.px(px(metrics.spacing_2 + metrics.spacing_3))
    } else {
        rest.gap(px(metrics.spacing_3)).px(px(metrics.spacing_3))
    };
    let mut states = StateStyle::new().default(rest);
    if !is_active {
        states = states
            .hover(StyleRefinement::default().text_color(theme.text_primary))
            .pressed(StyleRefinement::default().bg(theme.row_active));
    }
    control.states = states;
    let mut data = RowData::new(control, Msg::literal(if collapsed { String::new() } else { label.to_string() }));
    data.press.control.name = Some(Msg::literal(label));
    data.active = is_active;
    data.mark = Some(ChosenMark { state: Tri::from(is_active), semantics: Semantics::Select });
    data.leading = Some(icon);
    data.press.on_click = on_activate
        .map(|on_activate| Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| on_activate(item_id, window, cx)) as ClickCallback);
    div()
        .debug_selector(|| format!("greece-nav-item-{item_id}"))
        .child(data.root(window, cx))
}

/// The item's icon, or a lettered disc when it has none.
fn item_icon(icon: Option<IconSource>, label: &str, color: Hsla, cx: &App) -> gpui::AnyElement {
    let size = px(cx.theme().metrics.icon_size_lg);
    match icon {
        Some(IconSource::SvgPath(path)) if !path.is_empty() => {
            Icon::new(path).size(size).color(color).into_any_element()
        }
        Some(source @ IconSource::Image(_)) => {
            Icon::new(source).size(size).color(color).into_any_element()
        }
        _ => fallback_icon(label, color, cx).into_any_element(),
    }
}

/// Width of the collapsed icon rail.
fn rail_width(theme: &Theme) -> f32 {
    let metrics = &theme.metrics;
    metrics.icon_size_lg + (metrics.spacing_3 + metrics.spacing_2) * 2.0
}

/// Keyed state of the nav: the bounds probe and the last full width seen.
struct NavProbe {
    probe: BoundsProbe,
    expanded: f32,
}

fn nav_probe(window: &mut Window, cx: &mut App) -> gpui::Entity<NavProbe> {
    Scope::new(&"greece-nav-bar".into()).slot(Slot::Bounds, window, cx, |_, _| NavProbe {
        probe: BoundsProbe::new(),
        expanded: 0.0,
    })
}

/// The outer navigation landmark, full width or an icon rail.
fn frame(collapsed: bool, animated: Option<f32>, theme: &Theme) -> gpui::Stateful<gpui::Div> {
    let metrics = &theme.metrics;
    let nav = div()
        .id("greece-nav-bar")
        .debug_selector(|| "greece-nav-bar".to_string())
        .accessibility_id("greece-nav-bar")
        .role(Role::Navigation)
        .aria_label(Msg::key("greece-navbar-label").resolve())
        .flex()
        .flex_col()
        .flex_none()
        .relative()
        .h_full()
        .overflow_hidden()
        .bg(theme.sidebar)
        .border_r(px(metrics.border_width))
        .border_color(theme.sidebar_border)
        .text_color(theme.text_primary);
    if let Some(width) = animated {
        nav.w(px(width))
    } else if collapsed {
        nav.w(px(rail_width(theme)))
    } else {
        nav.w_full()
    }
}

/// Convenience constructor for a nav bar from a flat item list.
pub fn nav_bar(items: Vec<NavBarItem>) -> NavBar {
    NavBar::new(items)
}
