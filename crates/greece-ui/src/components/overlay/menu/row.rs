//! One menu row and the submenu beside it.
//!
//! Responsibility: draw a row with its ARIA state and wire hover and click.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{App, Bounds, Entity, Pixels, Role, StyleRefinement, Window, canvas, div, px, relative};

use super::{Callback, Menu, MenuItem, MenuState, Slot, after, check_leave, leave_delay, pick};
use crate::blocks::levels::TabStop;
use crate::blocks::prelude::*;
use crate::components::style::StateStyle;
use crate::components::Icon;
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

/// Shown in the gutter of a checked row. A glyph, not text, so it is not translated.
const CHECK_MARK: &str = "\u{2713}";
/// Shown at the end of a row that opens a submenu.
const SUBMENU_MARK: &str = "\u{203a}";
/// Gutter width in multiples of the medium icon size.
const GUTTER_ICONS: f32 = 1.25;

/// Where a row sits in its menu and what the menu knows about it.
pub(super) struct RowCtx<'a> {
    pub(super) state: &'a Entity<MenuState>,
    pub(super) slots: &'a Rc<Vec<Slot>>,
    pub(super) on_close: &'a Option<Callback>,
    pub(super) bounds: &'a Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
    pub(super) ix: usize,
    /// 1-based place among the pickable and labelled rows, and their count.
    pub(super) position: (usize, usize),
    pub(super) active: bool,
    pub(super) sub_open: bool,
    /// The open submenu came from hovering this row (see `MenuState`).
    pub(super) sub_by_hover: bool,
}

/// One row, with its open submenu beside it.
pub(super) fn item_row(
    ctx: &RowCtx,
    item: MenuItem,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let color = row_color(&item, &theme);
    let mut wrapper = div().relative().child(row_body(ctx, &item, color, &theme, window, cx));
    if ctx.sub_open {
        wrapper = wrapper.child(submenu(ctx, item, &theme, cx));
    }
    wrapper
}

fn row_color(item: &MenuItem, theme: &Theme) -> gpui::Hsla {
    if item.disabled {
        theme.text_disabled
    } else if item.destructive {
        theme.destructive
    } else {
        theme.popover_foreground
    }
}

/// The gutter cell: a check mark, the icon, or nothing.
fn gutter(item: &MenuItem, color: gpui::Hsla, theme: &Theme) -> gpui::Div {
    let metrics = &theme.metrics;
    div()
        .w(px(metrics.icon_size_md * GUTTER_ICONS))
        .flex_none()
        .child(match (&item.icon, item.checked) {
            (_, Some(true)) => div().child(CHECK_MARK).into_any_element(),
            (Some(icon), _) => Icon::new(icon.clone())
                .size(px(metrics.icon_size_md))
                .color(color)
                .into_any_element(),
            _ => div().into_any_element(),
        })
}

/// The row itself: a `Row` level with the menu's own cells, ARIA state, hover and click.
fn row_body(
    ctx: &RowCtx,
    item: &MenuItem,
    color: gpui::Hsla,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let metrics = &theme.metrics;
    let label = item.label.resolve();
    let role = if item.checked.is_some() {
        Role::MenuItemCheckBox
    } else {
        Role::MenuItem
    };
    // The row is a Control part: one hover listener, merged by `wire` (D13). It is not
    // focusable, the menu keeps focus and names the active row.
    let mut control = ControlData::new(item.id.clone(), role);
    control.name = Some(Msg::literal(label.clone()));
    control.disabled = item.disabled;
    control.tab_stop = TabStop::Skip;
    control.ring = false;
    control.frame.layer = Layer::Clear;
    control.frame.shape = Shape::new(Radius::Sm, Border::None);
    wire_hover(&mut control, ctx, item.disabled, leave_delay(theme));
    // The menu paints its own active fill (`row_hover` on the active row), so the
    // Row tint stays off (`tint = false`) and the look is unchanged.
    let mut look = StyleRefinement::default()
        .relative()
        .h(px(metrics.row_height_sm))
        .px(px(metrics.spacing_2))
        .gap(px(metrics.spacing_2))
        .text_color(color);
    if ctx.active && !item.disabled {
        look = look.bg(theme.row_hover);
    }
    control.states = StateStyle::new().default(look);
    let mut cells = vec![
        record_bounds(ctx).into_any_element(),
        gutter(item, color, theme).into_any_element(),
        div().flex_1().truncate().child(label.clone()).into_any_element(),
    ];
    if let Some(shortcut) = &item.shortcut {
        cells.push(
            div()
                .flex_none()
                .text_size(px(metrics.font_size_sm))
                .text_color(theme.text_secondary)
                .child(shortcut.resolve())
                .into_any_element(),
        );
    }
    if item.has_submenu() {
        cells.push(div().flex_none().child(SUBMENU_MARK).into_any_element());
    }
    let mut data = RowData::new(control, Msg::literal(label));
    data.tint = false;
    data.cells = Some(cells);
    data.position = Some(ctx.position);
    data.mark = item
        .checked
        .map(|on| ChosenMark::for_role(Tri::from(on), role));
    if item.has_submenu() {
        data.press.expanded = Some(ctx.sub_open);
    }
    let (state, slots, close, ix) = (ctx.state.clone(), ctx.slots.clone(), ctx.on_close.clone(), ctx.ix);
    data.press.on_click = Some(Rc::new(move |_, window, cx| {
        pick(&state, &slots, ix, &close, window, cx);
        window.refresh();
    }));
    data.root(window, cx)
}

/// An invisible layer that records where the row is painted, for pointer tracking.
fn record_bounds(ctx: &RowCtx) -> impl IntoElement {
    let (store, ix) = (ctx.bounds.clone(), ctx.ix);
    canvas(
        move |bounds, _, _| {
            if let Some(slot) = store.borrow_mut().get_mut(ix) {
                *slot = Some(bounds);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// Hover moves the active row and closes any other open submenu. On a row
/// with a submenu it opens that submenu after `metrics.motion.submenu_delay_ms`,
/// if the row is still hovered then. Leaving the row starts the close check
/// (see [`close_if_left`]). Subscribes to the row's one hover listener.
fn wire_hover(control: &mut ControlData, ctx: &RowCtx, disabled: bool, delay: Duration) {
    let ix = ctx.ix;
    let opens = !disabled && ctx.slots.get(ix).is_some_and(|s| s.has_submenu);
    let hover_state = ctx.state.clone();
    control.hover.push(Rc::new(move |hovered, window, cx| {
        if disabled {
            return;
        }
        if !hovered {
            hover_state.update(cx, |s, _| {
                if s.row_hover == Some(ix) {
                    s.row_hover = None;
                }
            });
            if opens {
                close_if_left(&hover_state, ix, delay, window, cx);
            }
            return;
        }
        hover_state.update(cx, |s, cx| {
            s.hover_open.cancel();
            s.active = Some(ix);
            s.row_hover = Some(ix);
            if s.open_sub != Some(ix) {
                s.open_sub = None;
                s.sub_by_hover = false;
                s.sub_hovered = false;
            }
            cx.notify();
        });
        window.refresh();
        if opens {
            let state = hover_state.clone();
            let open = state.read(cx).hover_open.clone();
            open.start(delay, cx, move |cx| {
                state.update(cx, |s, cx| {
                    if s.row_hover == Some(ix) && s.open_sub.is_none() {
                        s.open_sub = Some(ix);
                        s.sub_by_hover = true;
                        cx.notify();
                    }
                });
                cx.refresh_windows();
            });
        }
    }));
}

/// After `delay`, closes row `ix`'s submenu when neither the row nor the
/// submenu is hovered any more, however the submenu was opened. The delay is
/// the grace time to cross from the row into the submenu.
fn close_if_left(
    state: &Entity<MenuState>,
    ix: usize,
    delay: Duration,
    window: &mut gpui::Window,
    cx: &mut App,
) {
    let state = state.clone();
    after(delay, window, cx, move |window, cx| {
        state.update(cx, |s, cx| {
            let left = s.row_hover != Some(ix) && !s.sub_hovered;
            if s.open_sub == Some(ix) && left {
                s.open_sub = None;
                s.sub_by_hover = false;
                s.sub_hovered = false;
                cx.notify();
            }
        });
        window.refresh();
    });
}

/// The submenu, placed to the right of its menu (clear of the menu's padding
/// and border, so the two surfaces do not overlap). It stays open while the
/// pointer is over its row or over it, and closes once it is over neither.
/// A submenu opened by hover leaves focus in the parent menu.
fn submenu(ctx: &RowCtx, item: MenuItem, theme: &Theme, cx: &App) -> impl IntoElement {
    let back_state = ctx.state.clone();
    let leave_state = ctx.state.clone();
    let (ix, by_hover) = (ctx.ix, ctx.sub_by_hover);
    let parent_focus = ctx.state.read(cx).focus.clone();
    let metrics = &theme.metrics;
    // Row edge -> menu padding -> menu border -> a small gap.
    let offset = metrics.spacing_1 + metrics.border_width + metrics.spacing_1;
    let delay = leave_delay(theme);
    let mut sub = Menu::new((item.id.clone(), "submenu"))
        .autofocus(!by_hover)
        .occlude(true);
    sub.entries = item.submenu;
    sub.on_close = ctx.on_close.clone();
    let sub = sub.on_hover(Rc::new(move |hovered, window, cx| {
        leave_state.update(cx, |s, _| s.sub_hovered = hovered);
        if !hovered {
            close_if_left(&leave_state, ix, delay, window, cx);
            // Leaving the submenu may also leave the whole menu.
            if let Some(close) = leave_state.read(cx).leave_close.clone() {
                check_leave(&leave_state, close, delay, window, cx);
            }
        }
    }));
    let sub = sub.on_back(Rc::new(move |window, cx| {
        back_state.update(cx, |s, cx| {
            s.open_sub = None;
            s.sub_hovered = false;
            cx.notify();
        });
        window.focus(&parent_focus, cx);
    }));
    div()
        .id((item.id.clone(), "submenu-frame"))
        .absolute()
        .top(px(-metrics.spacing_1))
        .left(relative(1.0))
        .ml(px(offset))
        .child(sub)
}
