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

mod keys;
mod nav;
mod row;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Bounds, ElementId, Entity, FocusHandle, Pixels, Point, Role, SharedString, Window, div, px,
};

use crate::components::IconSource;
use crate::msg::Msg;
use crate::surface::Glass as _;
use crate::theme::{Theme, ThemeContextExt as _};

use nav::TypeBuffer;

/// Narrowest a menu gets, in multiples of the medium control height.
const MIN_WIDTH_CONTROLS: f32 = 6.0;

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
    pointer: Option<Point<Pixels>>,
    pick_on_release: bool,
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
            pointer: None,
            pick_on_release: false,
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

    /// Highlights the row under a held pointer (window coordinates). Pass
    /// `None` when the pointer is up. For long-press and drag onto an item.
    pub fn track_pointer(mut self, pointer: Option<Point<Pixels>>) -> Self {
        self.pointer = pointer;
        self
    }

    /// Picks the highlighted row when a tracked pointer goes back to `None`.
    pub fn pick_on_release(mut self, pick: bool) -> Self {
        self.pick_on_release = pick;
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
    /// A tracked pointer was down on the last frame.
    held: bool,
    /// Where each row was last painted. `None` for lines that are not rows.
    bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
}

/// What key handling needs to know about one entry.
struct Slot {
    pickable: bool,
    label: SharedString,
    has_submenu: bool,
    select: Option<Callback>,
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
                held: false,
                bounds: Rc::default(),
            });
        let slots = Rc::new(self.slots());
        self.follow_pointer(&state, &slots, window, cx);
        let (focus, active, open_sub) = {
            let s = state.read(cx);
            (s.focus.clone(), s.active, s.open_sub)
        };
        if self.autofocus && !state.read(cx).focused {
            state.update(cx, |s, _| s.focused = true);
            window.focus(&focus, cx);
        }

        let theme = cx.theme().clone();
        let total = slots
            .iter()
            .filter(|s| s.pickable || !s.label.is_empty())
            .count();
        let bounds = state.read(cx).bounds.clone();
        bounds.borrow_mut().resize(slots.len(), None);
        let keys = keys::KeyCtx {
            state: state.clone(),
            slots: slots.clone(),
            pickable: slots.iter().map(|s| s.pickable).collect(),
            close: self.on_close.clone(),
            back: self.on_back.clone(),
        };
        let list = container(&self.id, self.label.resolve(), &theme, &focus, cx)
            .on_key_down(move |event, window, cx| keys.handle(event, window, cx));

        let mut position = 0;
        let mut rows = Vec::with_capacity(self.entries.len());
        for (ix, entry) in self.entries.into_iter().enumerate() {
            rows.push(match entry {
                MenuEntry::Separator => separator(&theme).into_any_element(),
                MenuEntry::Heading(heading) => self::heading(&heading, &theme).into_any_element(),
                MenuEntry::Item(item) => {
                    position += 1;
                    let ctx = row::RowCtx {
                        state: &state,
                        slots: &slots,
                        on_close: &self.on_close,
                        ix,
                        position: (position, total),
                        bounds: &bounds,
                        active: active == Some(ix),
                        sub_open: open_sub == Some(ix),
                    };
                    row::item_row(&ctx, item, cx).into_any_element()
                }
            });
        }
        list.children(rows)
    }
}

impl Menu {
    /// Moves the active row under a tracked pointer. When the pointer is
    /// released and `pick_on_release` is set, picks the active row.
    fn follow_pointer(
        &self,
        state: &Entity<MenuState>,
        slots: &[Slot],
        window: &mut Window,
        cx: &mut App,
    ) {
        let (held, active) = {
            let s = state.read(cx);
            (s.held, s.active)
        };
        match self.pointer {
            Some(p) => {
                let pickable: Vec<bool> = slots.iter().map(|s| s.pickable).collect();
                let bounds = state.read(cx).bounds.clone();
                let hit = nav::row_under(&bounds.borrow(), &pickable, p);
                state.update(cx, |s, _| {
                    s.held = true;
                    if hit.is_some() && s.active != hit {
                        s.active = hit;
                        s.open_sub = None;
                    }
                });
            }
            None if held => {
                state.update(cx, |s, _| s.held = false);
                if let (true, Some(ix)) = (self.pick_on_release, active) {
                    pick(state, slots, ix, &self.on_close, window, cx);
                }
            }
            None => {}
        }
    }
}

/// The outer box: role, name, focus and the popover surface.
fn container(
    id: &ElementId,
    label: SharedString,
    theme: &Theme,
    focus: &FocusHandle,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let metrics = &theme.metrics;
    div()
        .id(id.clone())
        .accessibility_id(id.to_string())
        .role(Role::Menu)
        .aria_label(label)
        .track_focus(focus)
        .flex()
        .flex_col()
        .min_w(px(metrics.control_height_md * MIN_WIDTH_CONTROLS))
        .p(px(metrics.spacing_1))
        .rounded(px(metrics.radius_md))
        .popover_surface(cx)
        .text_size(px(metrics.font_size_md))
        .occlude()
}

/// A hairline between groups.
fn separator(theme: &Theme) -> gpui::Div {
    div()
        .h(px(theme.metrics.border_width))
        .my(px(theme.metrics.spacing_1))
        .bg(theme.border)
}

/// A caption over a group of rows.
fn heading(heading: &Msg, theme: &Theme) -> gpui::Div {
    div()
        .px(px(theme.metrics.spacing_2))
        .pt(px(theme.metrics.spacing_1))
        .text_size(px(theme.metrics.font_size_xs))
        .text_color(theme.text_secondary)
        .child(heading.resolve())
}
