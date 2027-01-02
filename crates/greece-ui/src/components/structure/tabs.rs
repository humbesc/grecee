//! Tabs: a strip of tab buttons and, optionally, the panel they switch.
//!
//! Responsibility: show which of several panels is chosen and report a
//! request to choose another. The chosen index stays with the caller
//! (controlled) when the caller passes it with `selected`. Without `selected`
//! the strip holds the choice itself, and when its id is a fixed name it saves
//! the choice through `UiMemory` on a user click or key and restores it next
//! run. What a panel holds is the caller's business.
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
//! Keyboard (WAI-ARIA tabs, automatic activation): the strip is one tab stop
//! (a [`Roving`] set). Left and Right (swapped in right-to-left locales) and
//! Home and End choose an enabled tab and move focus to it, without wrapping.
//! Tab leaves the strip. Enter and Space activate a focused tab.
//!
//! ```ignore
//! Tabs::new("view")
//!     .tab(Tab::new("list", "view-list"))
//!     .tab(Tab::new("grid", "view-grid"))
//!     .selected(index)
//!     .on_change(|next, _window, _cx| { /* store `next` */ })
//!     .content(|key, _window, _cx| panel_for(key).into_any_element())
//! ```
//!
//! The panel builder is repeatable: it is called for the chosen tab on every
//! render, and for the previous tab too while a panel swap runs. Ids of
//! focusable parts inside a panel must include the [`TabKey`], so two panels
//! alive together never share an id. Capture state by cloning it into the
//! closure.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, KeyDownEvent, Role, SharedString,
    Stateful, StyleRefinement, Window, div, px, transparent_black,
};

use crate::blocks::behavior::{BoundsProbe, RovingStop};
use crate::blocks::{Scope, Slot};
use crate::blocks::motion::ContentSwitch;
use crate::blocks::prelude::*;
use crate::blocks::behavior::Placement;
use crate::components::overlay::{Menu, MenuItem, Popover, Popovers};
use crate::components::structure::{child_id, layout_spring};
use crate::components::style::StateStyle;
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};
use crate::ui_memory::{UiKey, recall, remember};

/// The tabs drawn in the strip when `chosen` must stay visible.
fn visible(count: usize, chosen: usize, max: Option<usize>) -> std::ops::Range<usize> {
    match max {
        Some(max) => crate::blocks::window(count, chosen, max, WindowMode::KeepChosen),
        None => 0..count,
    }
}

/// How the strip draws the chosen tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabStyle {
    /// A filled track with a raised chosen tab.
    #[default]
    Segmented,
    /// A line under the chosen tab.
    Underline,
}

/// The id of a tab (`Tab::new(id, label)`), passed to the panel builder.
pub type TabKey = SharedString;

/// Builds the panel of one tab.
type PanelBuild = Rc<dyn Fn(&TabKey, &mut Window, &mut App) -> AnyElement>;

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

/// The strip of tab buttons.
#[derive(IntoElement)]
pub struct TabBar {
    id: ElementId,
    tabs: Vec<Tab>,
    /// The caller's value. `None`: the strip holds the choice (and may save it).
    selected: Option<usize>,
    /// The index drawn this frame. Set by `resolve`.
    chosen: usize,
    resolved: bool,
    style: TabStyle,
    max_visible: Option<usize>,
    label: Option<Msg>,
    on_change: Option<Change>,
}

/// The choice a strip holds when the caller passes none.
#[derive(Default)]
struct Held {
    /// The user's last choice, or the recalled one. Not clamped: a saved index
    /// past the end shows as the last tab and waits for the list to grow.
    wanted: usize,
    loaded: bool,
    /// `Some` when the id is stable enough to save under.
    key: Option<UiKey>,
}

/// Only a fixed name is a stable id; counters and pointers change between runs.
fn stable_name(id: &ElementId) -> Option<&str> {
    match id {
        ElementId::Name(name) => Some(name),
        _ => None,
    }
}

impl TabBar {
    /// Creates an empty strip with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            tabs: Vec::new(),
            selected: None,
            chosen: 0,
            resolved: false,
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

    /// Sets the chosen tab index. The caller then owns the choice and nothing is saved.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = Some(index);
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
        handle: FocusHandle,
        (probe, line): (&BoundsProbe, bool),
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = &cx.theme().clone();
        let tab = &self.tabs[index];
        let selected = index == self.chosen;
        let disabled = tab.disabled;
        let segmented = self.style == TabStyle::Segmented;
        let style = tab_style(theme, selected, segmented, line);
        let mut control = ControlData::new(child_id(&self.id, tab.id.clone()), Role::Tab);
        control.disabled = disabled;
        control.focus = Some(handle);
        control.states = style;
        let mut data = RowData::new(control, tab.label.clone());
        data.mark = Some(ChosenMark {
            state: Tri::from(selected),
            semantics: Semantics::Select,
        });
        data.position = Some((position + 1, self.tabs.len()));
        let element = div().flex_none().relative().child(probe.element());
        if !disabled && let Some(on_change) = self.on_change.clone() {
            let click = on_change;
            data.press.on_click =
                Some(Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    click(index, window, cx)
                }));
        }
        let row = data.root(window, cx);
        element.child(row).into_any_element()
    }

    /// The moving underline `(left, width)` in strip pixels, while it travels to the chosen
    /// tab (design 6.9, unknown target: bounds come from the last frame). `None` at rest, for
    /// the segmented style, and when motion is off or the bounds are not measured yet; the chosen
    /// tab then draws its own underline, in the same place.
    fn indicator(
        &self,
        strip: &BoundsProbe,
        probes: &[BoundsProbe],
        window: &mut Window,
        cx: &mut App,
    ) -> Option<(f32, f32)> {
        if self.style != TabStyle::Underline {
            return None;
        }
        let (origin, tab) = (strip.get(), probes.get(self.chosen)?.get());
        if tab.size.width <= px(0.0) {
            return None;
        }
        let left = (tab.origin.x - origin.origin.x).as_f32();
        let width = tab.size.width.as_f32();
        let id = child_id(&self.id, "indicator");
        let moved_left = layout_spring::width(&id, "left", left, false, window, cx);
        let moved_width = layout_spring::width(&id, "size", width, false, window, cx);
        (moved_left.is_some() || moved_width.is_some())
            .then(|| (moved_left.unwrap_or(left), moved_width.unwrap_or(width)))
    }

    /// Fixes the index to draw this frame and, when the caller passed none,
    /// takes it from the held state (recalled on the first frame) and routes
    /// user choices into that state. Safe to call twice.
    fn resolve(&mut self, window: &mut Window, cx: &mut App) {
        if std::mem::replace(&mut self.resolved, true) {
            return;
        }
        if let Some(index) = self.selected {
            self.chosen = index;
            return;
        }
        let held = Scope::new(&self.id).slot(Slot::Part("chosen"), window, cx, |_, _| Held::default());
        if !held.read(cx).loaded {
            let key = stable_name(&self.id).map(|name| UiKey::scoped("tab", name));
            let wanted = key.as_ref().and_then(|key| recall::<usize>(key, cx));
            held.update(cx, |h, _| {
                h.loaded = true;
                h.wanted = wanted.unwrap_or(0);
                h.key = key;
            });
        }
        let wanted = held.read(cx).wanted;
        // A saved index past the end, or on a disabled tab, is shown clamped and not written.
        let last = self.tabs.len().saturating_sub(1);
        self.chosen = match self.tabs.get(wanted) {
            Some(tab) if !tab.disabled => wanted,
            Some(_) => 0,
            None => wanted.min(last),
        };
        let caller = self.on_change.take();
        self.on_change = Some(Rc::new(move |index, window, cx| {
            let key = held.update(cx, |h, cx| {
                h.wanted = index;
                cx.notify();
                h.key.clone()
            });
            if let Some(key) = key {
                remember(&key, &index, cx);
            }
            window.refresh();
            if let Some(caller) = &caller {
                caller(index, window, cx);
            }
        }));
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

/// Keyed bounds probes: one for the strip and one per tab.
fn tab_probes(
    id: &ElementId,
    count: usize,
    window: &mut Window,
    cx: &mut App,
) -> (BoundsProbe, Vec<BoundsProbe>) {
    let state = Scope::new(&child_id(id, "probes")).slot(Slot::Bounds, window, cx, |_, _| {
        (BoundsProbe::new(), Vec::<BoundsProbe>::new())
    });
    state.update(cx, |(_, tabs), _| tabs.resize_with(count, BoundsProbe::new));
    let (strip, tabs) = state.read(cx);
    (strip.clone(), tabs.clone())
}

/// The look of one tab in each state.
fn tab_style(theme: &Theme, selected: bool, segmented: bool, line: bool) -> StateStyle {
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
    if selected && !segmented && line {
        base = base
            .border_b(px(metrics.border_width * 2.0))
            .border_color(theme.accent)
            .rounded(px(metrics.spacing_0));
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
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.resolve(window, cx);
        let popovers = Scope::new(&self.id)
            .slot(Slot::Part("more"), window, cx, |_, _| Popovers::new())
            .read(cx)
            .clone();
        let theme = &cx.theme().clone();
        let count = self.tabs.len();
        let shown = visible(count, self.chosen, self.max_visible);
        let rest: Vec<usize> = (0..count).filter(|i| !shown.contains(i)).collect();
        // One tab stop: the chosen tab, or the first enabled one.
        let roving = Roving {
            id: child_id(&self.id, "roving"),
            len: shown.len(),
            axis: Axis::Horizontal,
            mode: RovingMode::Handles,
            edge: Edge::Clamp,
            follow: true,
            typeahead: false,
        };
        let state = roving.state(window, cx);
        let enabled: Vec<bool> = shown.clone().map(|i| !self.tabs[i].disabled).collect();
        let chosen = self.chosen.checked_sub(shown.start);
        let handles: Rc<Vec<FocusHandle>> = Rc::new(
            (0..shown.len())
                .filter_map(|p| state.read(cx).handle(p).cloned())
                .enumerate()
                .map(|(p, h)| h.tab_stop(roving.tab_stop(p, chosen, &enabled) == RovingStop::Own))
                .collect(),
        );
        let (strip_probe, probes) = tab_probes(&self.id, count, window, cx);
        let indicator = self.indicator(&strip_probe, &probes, window, cx);
        let moving = indicator.is_some();
        let mut strip = self.strip(theme).relative().child(strip_probe.element());
        if let Some((left, width)) = indicator {
            let metrics = &theme.metrics;
            strip = strip.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left(px(left))
                    .w(px(width))
                    .h(px(metrics.border_width * 2.0))
                    .bg(theme.accent),
            );
        }
        if let Some(on_change) = self.on_change.clone() {
            let (handles, roving, max, start) =
                (handles.clone(), roving.clone(), self.max_visible, shown.start);
            let disabled: Vec<bool> = self.tabs.iter().map(|t| t.disabled).collect();
            strip = strip.on_key_down(move |event: &KeyDownEvent, window, cx| {
                let Some(pos) = handles.iter().position(|h| h.is_focused(window)) else {
                    return;
                };
                let enabled: Vec<bool> =
                    disabled[start..start + handles.len()].iter().map(|d| !d).collect();
                let Some(target) = roving
                    .on_key(event, Some(pos), &enabled, TextDir::locale())
                    .filter(|&t| t != pos)
                    .map(|t| start + t)
                else {
                    return;
                };
                // The caller will choose `target`; focus the slot it lands in.
                let landing = target - visible(disabled.len(), target, max).start;
                if let Some(handle) = handles.get(landing) {
                    window.focus(handle, cx);
                }
                on_change(target, window, cx);
                cx.stop_propagation();
            });
        }
        for (position, index) in shown.enumerate() {
            let handle = handles[position].clone();
            strip = strip.child(self.tab_element(index, position, handle, (&probes[index], !moving), window, cx));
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
    labels: Vec<(TabKey, Msg)>,
    content: Option<PanelBuild>,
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
        self.labels.push((tab.id.clone(), tab.label.clone()));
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

    /// Sets the panel builder. It is called for the chosen tab on every render
    /// (and for the previous tab during a swap), so it must be repeatable and
    /// ids of focusable parts inside must include the [`TabKey`].
    pub fn content(
        mut self,
        build: impl Fn(&TabKey, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.content = Some(Rc::new(build));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.bar.resolve(window, cx);
        let tabs_id = self.bar.id.clone();
        let chosen = self.labels.get(self.bar.chosen).cloned();
        let mut root = div()
            .flex()
            .flex_col()
            .gap(px(cx.theme().metrics.spacing_2))
            .child(self.bar);
        if let (Some(build), Some((key, chosen))) = (self.content, chosen) {
            // Each panel root is keyed by (tabs id, key), so two panels alive together differ.
            let scoped = {
                let tabs_id = tabs_id.clone();
                move |key: &TabKey, window: &mut Window, cx: &mut App| {
                    div()
                        .id((tabs_id.clone(), key.clone()))
                        .child(build(key, window, cx))
                        .into_any_element()
                }
            };
            let panel = ContentSwitch::new((tabs_id, "panel"), key).render(&scoped, window, cx);
            root = root.child(
                div()
                    .id("greece-tab-panel")
                    .role(Role::TabPanel)
                    .aria_label(
                        Msg::key("greece-tabs-panel")
                            .arg("label", chosen.resolve().to_string())
                            .resolve(),
                    )
                    .child(panel),
            );
        }
        root
    }
}
