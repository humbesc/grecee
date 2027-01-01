//! A menu of items with separators, headings, checks and submenus.
//!
//! Responsibility: draw a list of actions and move a single active row
//! through it by keyboard or pointer. Where the menu floats is not its
//! business: [`Popover`](super::Popover) and [`Popup`](super::Popup) place it.
//!
//! Layer: `popover` (see [`Glass::popover_surface`]).
//!
//! Keyboard (WAI-ARIA menu pattern): Down and Up move the active row and wrap,
//! Home and End jump to the ends, Enter or Space picks the row (or opens its
//! submenu), Right opens a submenu, Left or Escape closes a submenu, Escape at
//! the top level closes the menu, and typing letters jumps to the next row
//! whose label starts with them. Disabled rows are skipped.
//!
//! ```ignore
//! Menu::new("file-menu")
//!     .heading("menu-file")
//!     .item(MenuItem::new("open", "menu-open").shortcut(Msg::literal("Ctrl+O")).on_select(|_, _| {}))
//!     .separator()
//!     .item(MenuItem::new("quit", "menu-quit").destructive(true))
//!     .autofocus(true)
//!     .on_close(|_, _| {})
//! ```

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    App, ElementId, Entity, FocusHandle, Role, SharedString, Toggled, Window, div, px, relative,
};

use crate::components::{Icon, IconSource};
use crate::msg::Msg;
use crate::surface::Glass as _;
use crate::theme::ThemeContextExt as _;

/// Shown in the gutter of a checked row. A glyph, not text, so it is not translated.
const CHECK_MARK: &str = "\u{2713}";
/// Shown at the end of a row that opens a submenu.
const SUBMENU_MARK: &str = "\u{203a}";
/// Gutter width in multiples of the medium icon size.
const GUTTER_ICONS: f32 = 1.25;
/// Narrowest a menu gets, in multiples of the medium control height.
const MIN_WIDTH_CONTROLS: f32 = 6.0;
/// How long a pause ends a type-to-search word.
const TYPEAHEAD_RESET: Duration = Duration::from_millis(900);

type Callback = Rc<dyn Fn(&mut Window, &mut App)>;

/// One selectable row of a [`Menu`].
#[derive(Clone)]
pub struct MenuItem {
    id: ElementId,
    label: Msg,
    icon: Option<IconSource>,
    shortcut: Option<Msg>,
    checked: Option<bool>,
    disabled: bool,
    destructive: bool,
    submenu: Vec<MenuEntry>,
    on_select: Option<Callback>,
}

impl MenuItem {
    /// Creates a row with a stable id and a label message.
    pub fn new(id: impl Into<ElementId>, label: impl Into<Msg>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            shortcut: None,
            checked: None,
            disabled: false,
            destructive: false,
            submenu: Vec::new(),
            on_select: None,
        }
    }

    /// Adds a leading icon.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Shows a shortcut hint at the end of the row.
    pub fn shortcut(mut self, shortcut: impl Into<Msg>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Makes the row a check item, checked or not.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Sets whether the row can be picked.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the action as dangerous. It is drawn in the destructive color.
    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    /// Adds an entry to the submenu this row opens.
    pub fn submenu_entry(mut self, entry: impl Into<MenuEntry>) -> Self {
        self.submenu.push(entry.into());
        self
    }

    /// Adds a plain item to the submenu this row opens.
    pub fn submenu_item(self, item: MenuItem) -> Self {
        self.submenu_entry(MenuEntry::Item(item))
    }

    /// Runs when the row is picked. Not called for rows that open a submenu.
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    fn has_submenu(&self) -> bool {
        !self.submenu.is_empty()
    }
}

/// One line of a [`Menu`].
#[derive(Clone)]
pub enum MenuEntry {
    /// A row that can be picked.
    Item(MenuItem),
    /// A hairline between groups of rows.
    Separator,
    /// A caption over a group of rows. It cannot be picked.
    Heading(Msg),
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        MenuEntry::Item(item)
    }
}

/// A menu of [`MenuEntry`] lines.
#[derive(IntoElement)]
pub struct Menu {
    id: ElementId,
    entries: Vec<MenuEntry>,
    label: Msg,
    autofocus: bool,
    on_close: Option<Callback>,
    on_back: Option<Callback>,
}

impl Menu {
    /// Creates an empty menu with a stable id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            entries: Vec::new(),
            label: Msg::key("greece-overlay-menu-label"),
            autofocus: false,
            on_close: None,
            on_back: None,
        }
    }

    /// Adds a row.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(MenuEntry::Item(item));
        self
    }

    /// Adds a hairline between groups.
    pub fn separator(mut self) -> Self {
        self.entries.push(MenuEntry::Separator);
        self
    }

    /// Adds a caption over the rows that follow.
    pub fn heading(mut self, heading: impl Into<Msg>) -> Self {
        self.entries.push(MenuEntry::Heading(heading.into()));
        self
    }

    /// Adds any entry.
    pub fn entry(mut self, entry: impl Into<MenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    /// Overrides the accessible name of the menu.
    pub fn aria_label(mut self, label: impl Into<Msg>) -> Self {
        self.label = label.into();
        self
    }

    /// Takes keyboard focus when first drawn. Use it for floating menus.
    pub fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    /// Runs when the menu should go away: a row was picked, or Escape was
    /// pressed at the top level.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Runs on Left or Escape when the menu is a submenu of another.
    fn on_back(mut self, handler: Callback) -> Self {
        self.on_back = Some(handler);
        self
    }
}

/// Where the keyboard is in a menu. Lives in a keyed entity.
struct MenuState {
    focus: FocusHandle,
    active: Option<usize>,
    open_sub: Option<usize>,
    typed: TypeBuffer,
    focused: bool,
}

/// What key handling needs to know about one entry.
struct Slot {
    pickable: bool,
    label: SharedString,
    has_submenu: bool,
    select: Option<Callback>,
}

/// The next pickable index after `from`, wrapping. `None` when nothing is pickable.
fn step(pickable: &[bool], from: Option<usize>, forward: bool) -> Option<usize> {
    let n = pickable.len();
    if n == 0 {
        return None;
    }
    let start = match (from, forward) {
        (Some(i), _) => i,
        (None, true) => n - 1,
        (None, false) => 0,
    };
    (1..=n)
        .map(|k| {
            if forward {
                (start + k) % n
            } else {
                (start + n - (k % n)) % n
            }
        })
        .find(|&i| pickable[i])
}

/// The first or last pickable index.
fn edge(pickable: &[bool], last: bool) -> Option<usize> {
    if last {
        pickable.iter().rposition(|&p| p)
    } else {
        pickable.iter().position(|&p| p)
    }
}

/// The pickable index whose label starts with `typed`, ignoring case. One
/// letter searches after `from`, so repeating it cycles. A longer word
/// searches from `from`, so it keeps the current row when it still matches.
fn typeahead(rows: &[(bool, &str)], from: Option<usize>, typed: &str) -> Option<usize> {
    let n = rows.len();
    let typed = typed.to_lowercase();
    let skip = usize::from(typed.chars().count() == 1);
    let start = from.map_or(0, |i| i + skip);
    (0..n)
        .map(|k| (start + k) % n)
        .find(|&i| rows[i].0 && rows[i].1.to_lowercase().starts_with(&typed))
}

/// The letters typed so far for type-to-search.
#[derive(Default)]
struct TypeBuffer {
    text: String,
    at: Option<Instant>,
}

impl TypeBuffer {
    /// Adds `text` to the word, or starts a new word after a pause.
    fn push(&mut self, text: &str, now: Instant) -> &str {
        let stale = self
            .at
            .is_none_or(|at| now.saturating_duration_since(at) > TYPEAHEAD_RESET);
        if stale {
            self.text.clear();
        }
        self.text.push_str(text);
        self.at = Some(now);
        &self.text
    }
}

impl Menu {
    fn slots(&self) -> Vec<Slot> {
        self.entries
            .iter()
            .map(|entry| match entry {
                MenuEntry::Item(item) => Slot {
                    pickable: !item.disabled,
                    label: item.label.resolve(),
                    has_submenu: item.has_submenu(),
                    select: item.on_select.clone(),
                },
                MenuEntry::Separator | MenuEntry::Heading(_) => Slot {
                    pickable: false,
                    label: SharedString::default(),
                    has_submenu: false,
                    select: None,
                },
            })
            .collect()
    }
}

/// Picks row `ix`: opens its submenu, or runs its handler and closes the menu.
fn pick(
    state: &Entity<MenuState>,
    slots: &[Slot],
    ix: usize,
    on_close: &Option<Callback>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(slot) = slots.get(ix).filter(|s| s.pickable) else {
        return;
    };
    if slot.has_submenu {
        state.update(cx, |s, cx| {
            s.open_sub = Some(ix);
            s.active = Some(ix);
            cx.notify();
        });
        return;
    }
    if let Some(select) = &slot.select {
        select(window, cx);
    }
    if let Some(close) = on_close {
        close(window, cx);
    }
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            window.use_keyed_state((self.id.clone(), "menu-state"), cx, |_, cx| MenuState {
                focus: cx.focus_handle(),
                active: None,
                open_sub: None,
                typed: TypeBuffer::default(),
                focused: false,
            });
        let slots = Rc::new(self.slots());
        let (focus, active, open_sub) = {
            let s = state.read(cx);
            (s.focus.clone(), s.active, s.open_sub)
        };
        if self.autofocus && !state.read(cx).focused {
            state.update(cx, |s, _| s.focused = true);
            window.focus(&focus, cx);
        }

        let theme = cx.theme().clone();
        let metrics = &theme.metrics;
        let label = self.label.resolve();
        let total = slots
            .iter()
            .filter(|s| s.pickable || !s.label.is_empty())
            .count();
        let (on_close, on_back) = (self.on_close.clone(), self.on_back.clone());

        let key_state = state.clone();
        let key_slots = slots.clone();
        let (key_close, key_back) = (on_close.clone(), on_back.clone());
        let pickable: Vec<bool> = slots.iter().map(|s| s.pickable).collect();

        let mut list = div()
            .id(self.id.clone())
            .accessibility_id(self.id.to_string())
            .role(Role::Menu)
            .aria_label(label)
            .track_focus(&focus)
            .flex()
            .flex_col()
            .min_w(px(metrics.control_height_md * MIN_WIDTH_CONTROLS))
            .p(px(metrics.spacing_1))
            .rounded(px(metrics.radius_md))
            .popover_surface(cx)
            .text_size(px(metrics.font_size_md))
            .occlude()
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                let (active, open_sub) = {
                    let s = key_state.read(cx);
                    (s.active, s.open_sub)
                };
                let move_to = |to: Option<usize>, cx: &mut App| {
                    if to.is_some() {
                        key_state.update(cx, |s, cx| {
                            s.active = to;
                            s.open_sub = None;
                            cx.notify();
                        });
                    }
                };
                let mut handled = true;
                match key {
                    "down" => move_to(step(&pickable, active, true), cx),
                    "up" => move_to(step(&pickable, active, false), cx),
                    "home" => move_to(edge(&pickable, false), cx),
                    "end" => move_to(edge(&pickable, true), cx),
                    "right" => {
                        if let Some(ix) = active.filter(|&i| key_slots[i].has_submenu) {
                            pick(&key_state, &key_slots, ix, &key_close, window, cx);
                        }
                    }
                    "left" | "escape" if open_sub.is_some() => {
                        key_state.update(cx, |s, cx| {
                            s.open_sub = None;
                            cx.notify();
                        });
                    }
                    "left" => {
                        if let Some(back) = &key_back {
                            back(window, cx);
                        }
                    }
                    "escape" => {
                        let exit = key_back.as_ref().or(key_close.as_ref());
                        if let Some(exit) = exit {
                            exit(window, cx);
                        }
                    }
                    "enter" | "space" => {
                        if let Some(ix) = active {
                            pick(&key_state, &key_slots, ix, &key_close, window, cx);
                        }
                    }
                    _ => handled = false,
                }
                if !handled {
                    let m = event.keystroke.modifiers;
                    let typed = event
                        .keystroke
                        .key_char
                        .as_deref()
                        .filter(|_| !m.control && !m.alt && !m.platform);
                    if let Some(text) = typed.filter(|t| t.chars().all(|c| !c.is_control())) {
                        let rows: Vec<(bool, &str)> = key_slots
                            .iter()
                            .map(|s| (s.pickable, s.label.as_ref()))
                            .collect();
                        let hit = key_state.update(cx, |s, _| {
                            let word = s.typed.push(text, Instant::now()).to_owned();
                            typeahead(&rows, s.active, &word)
                        });
                        move_to(hit, cx);
                        handled = true;
                    }
                }
                if handled {
                    cx.stop_propagation();
                    window.refresh();
                }
            });

        let mut position = 0;
        for (ix, entry) in self.entries.into_iter().enumerate() {
            match entry {
                MenuEntry::Separator => {
                    list = list.child(
                        div()
                            .h(px(metrics.border_width))
                            .my(px(metrics.spacing_1))
                            .bg(theme.border),
                    );
                }
                MenuEntry::Heading(heading) => {
                    list = list.child(
                        div()
                            .px(px(metrics.spacing_2))
                            .pt(px(metrics.spacing_1))
                            .text_size(px(metrics.font_size_xs))
                            .text_color(theme.text_secondary)
                            .child(heading.resolve()),
                    );
                }
                MenuEntry::Item(item) => {
                    position += 1;
                    let row = item_row(
                        &state,
                        &slots,
                        &on_close,
                        ix,
                        (position, total),
                        active == Some(ix),
                        open_sub == Some(ix),
                        item,
                        window,
                        cx,
                    );
                    list = list.child(row);
                }
            }
        }
        list
    }
}

/// One row, with its open submenu beside it.
#[allow(clippy::too_many_arguments)]
fn item_row(
    state: &Entity<MenuState>,
    slots: &Rc<Vec<Slot>>,
    on_close: &Option<Callback>,
    ix: usize,
    (position, total): (usize, usize),
    active: bool,
    sub_open: bool,
    item: MenuItem,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let metrics = &theme.metrics;
    let label = item.label.resolve();
    let color = if item.disabled {
        theme.text_disabled
    } else if item.destructive {
        theme.destructive
    } else {
        theme.popover_foreground
    };
    let role = if item.checked.is_some() {
        Role::MenuItemCheckBox
    } else {
        Role::MenuItem
    };
    let gutter = px(metrics.icon_size_md * GUTTER_ICONS);

    let mut row = div()
        .id((item.id.clone(), "row"))
        .accessibility_id(item.id.to_string())
        .role(role)
        .aria_label(label.clone())
        .aria_position_in_set(position)
        .aria_size_of_set(total)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(metrics.spacing_2))
        .h(px(metrics.row_height_sm))
        .px(px(metrics.spacing_2))
        .rounded(px(metrics.radius_sm))
        .text_color(color)
        .when(active && !item.disabled, |this| this.bg(theme.row_hover))
        .child(
            div()
                .w(gutter)
                .flex_none()
                .child(match (&item.icon, item.checked) {
                    (_, Some(true)) => div().child(CHECK_MARK).into_any_element(),
                    (Some(icon), _) => Icon::new(icon.clone())
                        .size(px(metrics.icon_size_md))
                        .color(color)
                        .into_any_element(),
                    _ => div().into_any_element(),
                }),
        )
        .child(div().flex_1().truncate().child(label));
    if let Some(checked) = item.checked {
        row = row.aria_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        });
    }
    if item.disabled {
        row = row.aria_disabled(true);
    }
    if item.has_submenu() {
        row = row.aria_expanded(sub_open);
    }
    if let Some(shortcut) = &item.shortcut {
        row = row.child(
            div()
                .flex_none()
                .text_size(px(metrics.font_size_sm))
                .text_color(theme.text_secondary)
                .child(shortcut.resolve()),
        );
    }
    if item.has_submenu() {
        row = row.child(div().flex_none().child(SUBMENU_MARK));
    }

    let (hover_state, click_state) = (state.clone(), state.clone());
    let (click_slots, click_close) = (slots.clone(), on_close.clone());
    let disabled = item.disabled;
    let row = row
        .on_hover(move |hovered, window, cx| {
            if *hovered && !disabled {
                hover_state.update(cx, |s, cx| {
                    if s.active != Some(ix) {
                        s.active = Some(ix);
                        s.open_sub = None;
                        cx.notify();
                    }
                });
                window.refresh();
            }
        })
        .on_click(move |_, window, cx| {
            pick(&click_state, &click_slots, ix, &click_close, window, cx);
            window.refresh();
        });

    let mut wrapper = div().relative().child(row);
    if sub_open {
        let back_state = state.clone();
        let parent_focus = state.read(cx).focus.clone();
        let mut sub = Menu::new((item.id.clone(), "submenu")).autofocus(true);
        sub.entries = item.submenu;
        sub.on_close = on_close.clone();
        let sub = sub.on_back(Rc::new(move |window, cx| {
            back_state.update(cx, |s, cx| {
                s.open_sub = None;
                cx.notify();
            });
            window.focus(&parent_focus, cx);
        }));
        wrapper = wrapper.child(
            div()
                .absolute()
                .top(px(-metrics.spacing_1))
                .left(relative(1.0))
                .child(sub),
        );
    }
    let _ = window;
    wrapper
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_skips_disabled_and_wraps() {
        let p = [true, false, true, true];
        assert_eq!(step(&p, None, true), Some(0));
        assert_eq!(step(&p, None, false), Some(3));
        assert_eq!(step(&p, Some(0), true), Some(2));
        assert_eq!(step(&p, Some(3), true), Some(0));
        assert_eq!(step(&p, Some(0), false), Some(3));
        assert_eq!(step(&p, Some(2), false), Some(0));
    }

    #[test]
    fn step_with_nothing_pickable_stays_none() {
        assert_eq!(step(&[false, false], Some(0), true), None);
        assert_eq!(step(&[], None, true), None);
    }

    #[test]
    fn edges_find_first_and_last() {
        let p = [false, true, true, false];
        assert_eq!(edge(&p, false), Some(1));
        assert_eq!(edge(&p, true), Some(2));
    }

    #[test]
    fn typeahead_cycles_single_letters_and_extends_words() {
        let rows = [
            (true, "Copy"),
            (true, "Cut"),
            (false, "Clear"),
            (true, "Paste"),
        ];
        assert_eq!(typeahead(&rows, None, "c"), Some(0));
        assert_eq!(typeahead(&rows, Some(0), "c"), Some(1));
        assert_eq!(typeahead(&rows, Some(1), "c"), Some(0));
        assert_eq!(typeahead(&rows, Some(0), "cu"), Some(1));
        assert_eq!(typeahead(&rows, Some(0), "co"), Some(0));
        assert_eq!(typeahead(&rows, None, "z"), None);
    }

    #[test]
    fn typed_word_restarts_after_a_pause() {
        let mut b = TypeBuffer::default();
        let t = Instant::now();
        assert_eq!(b.push("a", t), "a");
        assert_eq!(b.push("b", t + Duration::from_millis(100)), "ab");
        assert_eq!(b.push("c", t + Duration::from_secs(5)), "c");
    }
}
