//! Tabs: a strip of tab buttons and, optionally, the panel they switch.
//!
//! Responsibility: show which of several panels is chosen and report a
//! request to choose another. The chosen index stays with the caller
//! (controlled). What a panel holds is the caller's business.
//!
//! Layer: sits on whatever surface holds it. Two styles: [`TabStyle::Segmented`]
//! (a filled track with a raised chosen tab) and [`TabStyle::Underline`] (a
//! line under the chosen tab). States: default, hover, pressed, focus-visible,
//! selected, disabled. When [`TabBar::max_visible`] is set and there are more
//! tabs, the rest move into a "More" menu, and the chosen tab always stays in
//! the strip.
//!
//! Depends on `overlay` (`Menu`, `Popover`) for the "More" menu, through their
//! public items only. That edge is not drawn in plan 11.5.
//!
//! Keyboard (WAI-ARIA tabs, automatic activation): Left and Right choose the
//! previous or next enabled tab and move focus to it, without wrapping.
//! Tab enters and leaves the strip. Enter and Space activate a focused tab.
//!
//! ```ignore
//! Tabs::new("view")
//!     .tab(Tab::new("list", "view-list"))
//!     .tab(Tab::new("grid", "view-grid"))
//!     .selected(index)
//!     .on_change(|next, _window, _cx| { /* store `next` */ })
//!     .content(panel)
//! ```

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Div, ElementId, Role, SharedString, Stateful, StyleRefinement, Window, div,
    px, transparent_black,
};

use crate::blocks::prelude::*;
use crate::components::overlay::{Menu, MenuItem, Placement, Popover, Popovers};
use crate::components::structure::child_id;
use crate::components::style::StateStyle;
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

/// How the strip draws the chosen tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabStyle {
    /// A filled track with a raised chosen tab.
    #[default]
    Segmented,
    /// A line under the chosen tab.
    Underline,
}

/// One tab.
#[derive(Clone)]
pub struct Tab {
    id: SharedString,
    label: Msg,
    disabled: bool,
}

impl Tab {
    /// Creates a tab with a stable id and a label. A `&'static str` label is an i18n key.
    pub fn new(id: impl Into<SharedString>, label: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            disabled: false,
        }
    }

    /// Sets whether the tab can be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

type Change = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The next enabled tab from `from` in direction `dir` (-1 or 1), without wrapping.
fn step(disabled: &[bool], from: usize, dir: isize) -> Option<usize> {
    let mut at = from as isize + dir;
    while at >= 0 && (at as usize) < disabled.len() {
        if !disabled[at as usize] {
            return Some(at as usize);
        }
        at += dir;
    }
    None
}

/// Splits `count` tabs into the indexes kept in the strip and the indexes in
/// the menu. The chosen tab always stays in the strip.
fn split(count: usize, selected: usize, max: usize) -> (Vec<usize>, Vec<usize>) {
    let max = max.max(1);
    if count <= max {
        return ((0..count).collect(), Vec::new());
    }
    let mut shown: Vec<usize> = (0..max).collect();
    if selected >= max {
        shown[max - 1] = selected;
    }
    let rest = (0..count).filter(|i| !shown.contains(i)).collect();
    (shown, rest)
}

/// The strip of tab buttons.
#[derive(IntoElement)]
pub struct TabBar {
    id: ElementId,
    tabs: Vec<Tab>,
    selected: usize,
    style: TabStyle,
    max_visible: Option<usize>,
    label: Option<Msg>,
    on_change: Option<Change>,
}

impl TabBar {
    /// Creates an empty strip with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            tabs: Vec::new(),
            selected: 0,
            style: TabStyle::default(),
            max_visible: None,
            label: None,
            on_change: None,
        }
    }

    /// Adds a tab.
    pub fn tab(mut self, tab: Tab) -> Self {
        self.tabs.push(tab);
        self
    }

    /// Sets the chosen tab index.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    /// Sets how the chosen tab is drawn.
    pub fn tab_style(mut self, style: TabStyle) -> Self {
        self.style = style;
        self
    }

    /// Keeps at most `max` tabs in the strip and puts the rest in a menu.
    pub fn max_visible(mut self, max: usize) -> Self {
        self.max_visible = Some(max);
        self
    }

    /// Sets the accessible name of the strip.
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Reports the index the user asks for.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    fn tab_element(
        &self,
        index: usize,
        position: usize,
        disabled_flags: &Rc<Vec<bool>>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = &cx.theme().clone();
        let metrics = &theme.metrics;
        let tab = &self.tabs[index];
        let selected = index == self.selected;
        let disabled = tab.disabled;
        let segmented = self.style == TabStyle::Segmented;
        let style = tab_style(theme, selected, segmented);
        let label = tab.label.resolve();
        let mut control = ControlData::new(child_id(&self.id, tab.id.clone()), Role::Tab);
        control.name = Some(Msg::literal(label.clone()));
        control.disabled = disabled;
        control.states = style;
        let base = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .cursor_pointer();
        let mut element = control
            .wire(base, window, cx)
            .aria_selected(selected)
            .aria_position_in_set(position + 1)
            .aria_size_of_set(self.tabs.len());
        if !segmented && selected {
            element = element
                .border_b(px(metrics.border_width * 2.0))
                .border_color(theme.accent)
                .rounded(px(metrics.spacing_0));
        }
        if !disabled && let Some(on_change) = self.on_change.clone() {
            element = with_tab_input(element, index, on_change, disabled_flags.clone());
        }
        element.child(label).into_any_element()
    }

    /// The "More" menu holding the tabs that do not fit in the strip.
    fn more_menu(&self, rest: Vec<usize>, id: &ElementId) -> Menu {
        let mut menu = Menu::new(child_id(id, "menu"))
            .aria_label("greece-tabs-more")
            .autofocus(true)
            .occlude(true);
        for index in rest {
            let tab = &self.tabs[index];
            let mut item = MenuItem::new(tab.id.clone(), tab.label.clone()).disabled(tab.disabled);
            if let Some(on_change) = self.on_change.clone() {
                item = item.on_select(move |window, cx| on_change(index, window, cx));
            }
            menu = menu.item(item);
        }
        menu
    }
}

/// The look of one tab in each state.
fn tab_style(theme: &Theme, selected: bool, segmented: bool) -> StateStyle {
    let metrics = &theme.metrics;
    let mut base = StyleRefinement::default()
        .bg(transparent_black())
        .px(px(metrics.spacing_3))
        .h(px(metrics.control_height_md))
        .text_size(px(metrics.font_size_md))
        .rounded(px(metrics.radius_sm))
        .border(px(metrics.border_width))
        .border_color(transparent_black())
        .text_color(if selected {
            theme.text_primary
        } else {
            theme.text_secondary
        });
    if selected && segmented {
        base = base.bg(theme.surface).border_color(theme.border);
    }
    let mut style = StateStyle::new()
        .default(base)
        .disabled(StyleRefinement::default().text_color(theme.text_disabled));
    if !selected {
        style = style
            .hover(StyleRefinement::default().bg(theme.row_hover))
            .pressed(StyleRefinement::default().bg(theme.row_active));
    }
    style
}

/// Click picks the tab; Left and Right pick the neighbor and move focus.
fn with_tab_input<E: StatefulInteractiveElement>(
    element: E,
    index: usize,
    on_change: Change,
    flags: Rc<Vec<bool>>,
) -> E {
    let click = on_change.clone();
    element
        .on_click(move |_, window, cx| click(index, window, cx))
        .on_key_down(move |event, window, cx| {
            let dir = match event.keystroke.key.as_str() {
                "left" => -1,
                "right" => 1,
                _ => return,
            };
            if let Some(next) = step(&flags, index, dir) {
                on_change(next, window, cx);
                if dir < 0 {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                cx.stop_propagation();
            }
        })
}

/// The "…" button that opens the More menu.
fn more_trigger(
    theme: &Theme,
    more_id: &ElementId,
    popovers: &Popovers,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let metrics = &theme.metrics;
    let (toggle, toggle_id) = (popovers.clone(), more_id.clone());
    let mut control = ControlData::new(child_id(more_id, "button"), Role::Button);
    control.name = Some(Msg::key("greece-tabs-more"));
    control.frame.shape = Shape::new(Radius::Sm, Border::None);
    control.states = StateStyle::new()
        .default(
            StyleRefinement::default()
                .bg(transparent_black())
                .text_color(theme.text_secondary),
        )
        .hover(StyleRefinement::default().bg(theme.row_hover));
    let base = div()
        .flex()
        .items_center()
        .px(px(metrics.spacing_3))
        .h(px(metrics.control_height_md))
        .text_size(px(metrics.font_size_md))
        .cursor_pointer()
        .child("…");
    control
        .wire(base, window, cx)
        .on_click(move |_, window, _| toggle.toggle(toggle_id.clone(), window))
}

impl RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let popovers = window
            .use_keyed_state((self.id.clone(), "more"), cx, |_, _| Popovers::new())
            .read(cx)
            .clone();
        let theme = &cx.theme().clone();
        let flags = Rc::new(self.tabs.iter().map(|t| t.disabled).collect::<Vec<_>>());
        let (shown, rest) = match self.max_visible {
            Some(max) => split(self.tabs.len(), self.selected, max),
            None => ((0..self.tabs.len()).collect(), Vec::new()),
        };
        let mut strip = self.strip(theme);
        for (position, index) in shown.iter().enumerate() {
            strip = strip.child(self.tab_element(*index, position, &flags, window, cx));
        }
        if !rest.is_empty() {
            let more_id = child_id(&self.id, "more");
            strip = strip.child(
                Popover::new(more_id.clone())
                    .group(&popovers)
                    .open(popovers.is_open(&more_id))
                    .placement(Placement::BottomEnd)
                    .trigger(more_trigger(theme, &more_id, &popovers, window, cx))
                    .content(self.more_menu(rest, &more_id)),
            );
        }
        strip
    }
}

impl TabBar {
    /// The empty tab list landmark, filled or underlined by style.
    fn strip(&self, theme: &Theme) -> Stateful<Div> {
        let metrics = &theme.metrics;
        let label = self
            .label
            .as_ref()
            .map_or_else(|| Msg::key("greece-tabs-list").resolve(), Msg::resolve);
        let strip = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics.spacing_1))
            .id(child_id(&self.id, "list"))
            .role(Role::TabList)
            .aria_label(label);
        if self.style == TabStyle::Segmented {
            strip
                .p(px(metrics.spacing_1))
                .rounded(px(metrics.radius_md))
                .bg(theme.surface_hover)
        } else {
            strip
                .border_b(px(metrics.border_width))
                .border_color(theme.border)
        }
    }
}

/// A tab strip with the panel of the chosen tab.
#[derive(IntoElement)]
pub struct Tabs {
    bar: TabBar,
    labels: Vec<Msg>,
    content: Option<AnyElement>,
}

impl Tabs {
    /// Creates tabs with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            bar: TabBar::new(id),
            labels: Vec::new(),
            content: None,
        }
    }

    /// Adds a tab.
    pub fn tab(mut self, tab: Tab) -> Self {
        self.labels.push(tab.label.clone());
        self.bar = self.bar.tab(tab);
        self
    }

    /// Sets the chosen tab index.
    pub fn selected(mut self, index: usize) -> Self {
        self.bar = self.bar.selected(index);
        self
    }

    /// Sets how the chosen tab is drawn.
    pub fn tab_style(mut self, style: TabStyle) -> Self {
        self.bar = self.bar.tab_style(style);
        self
    }

    /// Keeps at most `max` tabs in the strip and puts the rest in a menu.
    pub fn max_visible(mut self, max: usize) -> Self {
        self.bar = self.bar.max_visible(max);
        self
    }

    /// Reports the index the user asks for.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.bar = self.bar.on_change(handler);
        self
    }

    /// Sets the panel shown for the chosen tab.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let metrics = &cx.theme().metrics;
        let chosen = self.labels.get(self.bar.selected).cloned();
        let mut root = div()
            .flex()
            .flex_col()
            .gap(px(metrics.spacing_2))
            .child(self.bar);
        if let (Some(content), Some(chosen)) = (self.content, chosen) {
            root = root.child(
                div()
                    .id("greece-tab-panel")
                    .role(Role::TabPanel)
                    .aria_label(
                        Msg::key("greece-tabs-panel")
                            .arg("label", chosen.resolve().to_string())
                            .resolve(),
                    )
                    .child(content),
            );
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_skips_disabled_and_stops_at_the_ends() {
        let d = [false, true, false];
        assert_eq!(step(&d, 0, 1), Some(2));
        assert_eq!(step(&d, 2, -1), Some(0));
        assert_eq!(step(&d, 0, -1), None);
        assert_eq!(step(&d, 2, 1), None);
    }

    #[test]
    fn split_keeps_the_chosen_tab_in_the_strip() {
        assert_eq!(split(3, 0, 5), (vec![0, 1, 2], vec![]));
        assert_eq!(split(6, 1, 3), (vec![0, 1, 2], vec![3, 4, 5]));
        assert_eq!(split(6, 5, 3), (vec![0, 1, 5], vec![2, 3, 4]));
    }
}
