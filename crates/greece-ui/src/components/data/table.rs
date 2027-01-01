//! A virtualized, sortable, selectable table.
//!
//! Responsibility: draw a header and a long list of rows from a
//! [`TableDelegate`], and report sort, selection and activation to the caller.
//! It holds no data and no sort or selection: the caller owns those and passes
//! them in on every render (controlled). Layer: `surface`.
//!
//! Rows are built only near the viewport, on top of [`VirtualListState`]. The
//! rows are drawn with GPUI's `list` directly and carry the `Row` role instead
//! of the `ListItem` role that [`VirtualList`](crate::VirtualList) would add,
//! because a table is not a list for assistive technology. A table narrower
//! than its columns' minimum widths scrolls sideways;
//! the header stays above the rows.
//!
//! ```ignore
//! let state = TableState::new(cx);
//! Table::new("songs", &state, "songs-label", Rc::new(delegate))
//!     .column(ColumnSpec::new("title", "songs-title").flex(1.0).sortable(true))
//!     .column(ColumnSpec::new("time", "songs-time").width(80.0).align(Align::End))
//!     .sort(sort)
//!     .selection(&selection, SelectionMode::Multi)
//!     .on_sort(|sort, _window, _cx| { /* re-sort the data */ })
//!     .on_select(|selection, _window, _cx| { /* keep it */ })
//! ```
//!
//! Keyboard (the table is one tab stop; see [`selection`](super::selection)):
//! Up, Down, Page Up, Page Down, Home, End move the cursor row; Shift extends
//! the selection; Space toggles the cursor row; Ctrl or Command and A select
//! all; Enter activates. A sortable header is activated by click or Enter.
//! States: default, row hover, selected, cursor (focused table), header
//! sorted. Semantics: `Table`, `ColumnHeader`, `Row` (selected, index), `Cell`.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, Role, SharedString, Stateful,
    StyleRefinement, Window,
    div, list, px,
};

use super::column::{Align, ColumnSpec, SortState, min_total};
use super::delegate::TableDelegate;
use super::selection::{ClickKeys, Grid, Selection, SelectionMode, TableKey, click, step};
use crate::a11y::{compound_accessibility_id, compound_id};
use crate::blocks::prelude::*;
use crate::components::style::StateStyle;
use crate::blocks::behavior::{Axis, Edge, Roving, RovingMode, TextDir};
use crate::components::feedback::EmptyState;
use crate::components::list::{EdgeFade, FadeEdge, VirtualListState};
use crate::msg::Msg;
use crate::theme::{Theme, ThemeContextExt as _};

/// Sort glyphs in a header. Decorative: the direction is also spoken through
/// the header's description.
const GLYPH_ASCENDING: &str = "\u{25B2}";
const GLYPH_DESCENDING: &str = "\u{25BC}";
/// Length of the fade under the header, in design pixels. Local detail.
const FADE_LENGTH: f32 = 12.0;

type SortFn = dyn Fn(SortState, &mut Window, &mut App);
type SelectFn = dyn Fn(&Selection, &mut Window, &mut App);
type ActivateFn = dyn Fn(usize, &mut Window, &mut App);

/// Caller-owned state that survives frames: scroll position, the cursor row
/// and the focus handle.
#[derive(Clone, Debug)]
pub struct TableState {
    rows: VirtualListState,
    cursor: Rc<Cell<Option<usize>>>,
    focus: FocusHandle,
}

impl TableState {
    /// State for an empty table. The row count follows the delegate.
    pub fn new(cx: &App) -> Self {
        Self {
            rows: VirtualListState::new(cx, 0),
            cursor: Rc::new(Cell::new(None)),
            focus: cx.focus_handle(),
        }
    }

    /// The cursor row (the row keys act on), if any.
    pub fn cursor(&self) -> Option<usize> {
        self.cursor.get()
    }

    /// Moves the cursor and scrolls it into view.
    pub fn set_cursor(&self, row: Option<usize>) {
        self.cursor.set(row);
        if let Some(row) = row {
            self.rows.scroll_to_item(row);
        }
    }

    /// The scrolling state of the rows.
    pub fn rows(&self) -> &VirtualListState {
        &self.rows
    }

    /// The focus handle of the table.
    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }
}

/// A table of rows and columns.
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    state: TableState,
    label: Msg,
    delegate: Rc<dyn TableDelegate>,
    columns: Vec<ColumnSpec>,
    sort: Option<SortState>,
    selection: Selection,
    mode: SelectionMode,
    empty: Msg,
    on_sort: Option<Rc<SortFn>>,
    on_select: Option<Rc<SelectFn>>,
    on_activate: Option<Rc<ActivateFn>>,
}

impl Table {
    /// A table named `label` (spoken by screen readers) that shows the rows of
    /// `delegate`.
    pub fn new(
        id: impl Into<ElementId>,
        state: &TableState,
        label: impl Into<Msg>,
        delegate: Rc<dyn TableDelegate>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: label.into(),
            delegate,
            columns: Vec::new(),
            sort: None,
            selection: Selection::none(),
            mode: SelectionMode::default(),
            empty: Msg::key("greece-table-empty"),
            on_sort: None,
            on_select: None,
            on_activate: None,
        }
    }

    /// Appends a column.
    pub fn column(mut self, column: ColumnSpec) -> Self {
        self.columns.push(column);
        self
    }

    /// The sort order to show in the headers.
    pub fn sort(mut self, sort: Option<SortState>) -> Self {
        self.sort = sort;
        self
    }

    /// The selected rows and how many may be selected.
    pub fn selection(mut self, selection: &Selection, mode: SelectionMode) -> Self {
        self.selection = selection.clone();
        self.mode = mode;
        self
    }

    /// The message shown when there are no rows.
    pub fn empty(mut self, message: impl Into<Msg>) -> Self {
        self.empty = message.into();
        self
    }

    /// Called when a sortable header is activated, with the requested order.
    pub fn on_sort(mut self, handler: impl Fn(SortState, &mut Window, &mut App) + 'static) -> Self {
        self.on_sort = Some(Rc::new(handler));
        self
    }

    /// Called with the new selection when a click or key changes it.
    pub fn on_select(
        mut self,
        handler: impl Fn(&Selection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Called with the row when it is activated by Enter or a double click.
    pub fn on_activate(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(handler));
        self
    }
}

/// A cell-shaped box: the column's width rules and alignment.
fn cell_box(column: &ColumnSpec, theme: &Theme) -> Div {
    let m = &theme.metrics;
    let scale = m.scale;
    let mut cell = div()
        .flex()
        .items_center()
        .overflow_hidden()
        .px(px(m.spacing_2))
        .min_w(px(column.min.min(column.width) * scale));
    let style = cell.style();
    style.flex_basis = Some(px(column.width * scale).into());
    style.flex_grow = Some(column.flex);
    style.flex_shrink = Some(if column.flex > 0.0 { 1.0 } else { 0.0 });
    match column.align {
        Align::Start => cell.justify_start(),
        Align::Center => cell.justify_center(),
        Align::End => cell.justify_end(),
    }
}

/// Id prefixes built once per render, so a row only clones a `SharedString`.
struct Ids {
    head: SharedString,
    head_row: ElementId,
    row: SharedString,
    cells: Vec<SharedString>,
}

impl Ids {
    fn new(table: &ElementId, columns: usize) -> Self {
        Self {
            head: format!("{table}-head").into(),
            head_row: ElementId::Name(format!("{table}-head-row").into()),
            row: format!("{table}-row").into(),
            cells: (0..columns).map(|col| format!("{table}-cell-{col}").into()).collect(),
        }
    }
}

/// Everything a header or a row needs from the table, cloned cheaply.
#[derive(Clone)]
struct Shared {
    ids: Rc<Ids>,
    columns: Rc<Vec<ColumnSpec>>,
    delegate: Rc<dyn TableDelegate>,
    state: TableState,
    selection: Selection,
    mode: SelectionMode,
    on_select: Option<Rc<SelectFn>>,
    on_activate: Option<Rc<ActivateFn>>,
}

impl Shared {
    fn header(&self, sort: Option<SortState>, on_sort: Option<Rc<SortFn>>, theme: &Theme) -> Stateful<Div> {
        let m = &theme.metrics;
        let cells = self.columns.iter().enumerate().map(|(ix, column)| {
            let id = compound_id(self.ids.head.clone(), column.id.clone());
            let sorted = sort.filter(|s| s.column == ix);
            let mut head = cell_box(column, theme)
                .gap(px(m.spacing_1))
                .id(id)
                .accessibility_id(compound_accessibility_id(
                    self.ids.head.clone(),
                    column.id.clone(),
                ))
                .role(Role::ColumnHeader)
                .aria_label(column.title.resolve())
                .aria_column_index(ix + 1)
                .child(column.title.resolve());
            if let Some(sorted) = sorted {
                let glyph = match sorted.direction {
                    super::column::SortDirection::Ascending => GLYPH_ASCENDING,
                    super::column::SortDirection::Descending => GLYPH_DESCENDING,
                };
                head = head
                    .aria_description(Msg::key(sorted.direction.key()).resolve())
                    .child(div().text_size(px(m.font_size_xs)).child(glyph));
            }
            match (column.sortable, &on_sort) {
                (true, Some(on_sort)) => {
                    let on_sort = on_sort.clone();
                    head.cursor_pointer()
                        .hover(|s| s.bg(theme.surface_hover))
                        .focusable()
                        .on_click(move |_, window, cx| {
                            on_sort(SortState::after_click(sort, ix), window, cx);
                        })
                        .into_any_element()
                }
                _ => head.into_any_element(),
            }
        });
        div()
            .flex()
            .flex_none()
            .w_full()
            .h(px(m.row_height_md))
            .items_center()
            .bg(theme.table_head)
            .text_color(theme.table_head_foreground)
            .text_size(px(m.font_size_sm))
            .border_b(px(m.border_width))
            .border_color(theme.table_row_border)
            .children(cells)
            .id(self.ids.head_row.clone())
            .role(Role::Row)
            .aria_row_index(1)
    }

    fn row(&self, ix: usize, count: usize, focused: bool, window: &mut Window, cx: &mut App) -> AnyElement {
        let theme = cx.theme().clone();
        let m = &theme.metrics;
        let stable = self.delegate.row_id(ix);
        let selected = self.selection.contains(ix);
        let at_cursor = focused && self.state.cursor() == Some(ix);
        let cells: Vec<AnyElement> = self
            .columns
            .iter()
            .enumerate()
            .map(|(col, column)| {
                let content = self.delegate.cell(ix, col, window, cx);
                let id = compound_id(self.ids.cells[col].clone(), stable.clone());
                cell_box(column, &theme)
                    .id(id)
                    .role(Role::Cell)
                    .aria_column_index(col + 1)
                    .child(content)
                    .into_any_element()
            })
            .collect();
        let bg = if selected { theme.selection } else { gpui::transparent_black() };
        let edge = if at_cursor { theme.table_active_border } else { gpui::transparent_black() };
        let this = self.clone();
        let mut control = ControlData::new(compound_id(self.ids.row.clone(), stable), Role::Row);
        control.tab_stop = crate::blocks::levels::TabStop::Skip;
        control.ring = false;
        control.frame.layer = Layer::Clear;
        control.states = StateStyle::new().default(
            StyleRefinement::default()
                .w_full()
                .h(px(m.row_height_md))
                .bg(bg)
                .border_l(px(m.focus_ring_width))
                .border_color(edge)
                .text_size(px(m.font_size_md)),
        );
        let label = self.delegate.row_label(ix);
        let mut data = RowData::new(control, label.clone().unwrap_or_default());
        data.press.control.name = label.map(Msg::literal);
        data.cells = Some(cells);
        data.position = Some((ix + 1, count));
        data.press.on_click = Some(Rc::new(move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
            this.clicked(ix, event, window, cx)
        }));
        if self.mode != SelectionMode::None {
            data.mark = Some(ChosenMark { state: Tri::from(selected), semantics: Semantics::Select });
        }
        data.root(window, cx).into_any_element()
    }

    fn clicked(&self, ix: usize, event: &ClickEvent, window: &mut Window, cx: &mut App) {
        let modifiers = event.modifiers();
        let keys = ClickKeys {
            shift: modifiers.shift,
            secondary: modifiers.secondary(cx),
        };
        window.focus(&self.state.focus, cx);
        self.state.cursor.set(Some(ix));
        let next = click(ix, keys, &self.selection, self.mode);
        if next != self.selection {
            if let Some(on_select) = &self.on_select {
                on_select(&next, window, cx);
            }
        }
        if event.click_count() == 2 {
            if let Some(on_activate) = &self.on_activate {
                on_activate(ix, window, cx);
            }
        }
        window.refresh();
    }

    fn key(&self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut App) {
        let modifiers = event.keystroke.modifiers;
        let count = self.delegate.row_count();
        // Focus stays on the table; `Roving` only says which row the cursor moves to.
        let roving = Roving {
            id: self.ids.head_row.clone(),
            len: count,
            axis: Axis::Vertical,
            mode: RovingMode::ActiveDescendant,
            edge: Edge::Clamp,
            follow: self.mode == SelectionMode::Single,
            typeahead: false,
        };
        let moved = roving.on_key(event, self.state.cursor(), &vec![true; count], TextDir::locale());
        let Some(key) = moved
            .map(TableKey::Move)
            .or_else(|| TableKey::parse(&event.keystroke.key, modifiers, modifiers.secondary(cx)))
        else {
            return;
        };
        let row_h = px(cx.theme().metrics.row_height_md);
        let viewport = self.state.rows.list_state().viewport_bounds().size.height;
        let grid = Grid {
            count,
            page: ((viewport / row_h) as usize).saturating_sub(1),
            mode: self.mode,
        };
        let out = step(key, modifiers.shift, self.state.cursor(), &self.selection, grid);
        self.state.set_cursor(out.cursor);
        if out.selection != self.selection {
            if let Some(on_select) = &self.on_select {
                on_select(&out.selection, window, cx);
            }
        }
        if let (Some(row), Some(on_activate)) = (out.activate, &self.on_activate) {
            on_activate(row, window, cx);
        }
        window.refresh();
        cx.stop_propagation();
    }
}

impl RenderOnce for Table {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let m = &theme.metrics;
        let count = self.delegate.row_count();
        self.state.rows.set_item_count(count);
        let focused = self.state.focus.contains_focused(window, cx);
        let columns = Rc::new(self.columns);
        let ids = Rc::new(Ids::new(&self.id, columns.len()));
        let shared = Shared {
            ids,
            columns: columns.clone(),
            delegate: self.delegate,
            state: self.state.clone(),
            selection: self.selection,
            mode: self.mode,
            on_select: self.on_select,
            on_activate: self.on_activate,
        };
        let header = shared.header(self.sort, self.on_sort, &theme);

        let body = if count == 0 {
            div()
                .flex_1()
                .flex()
                .child(EmptyState::new(ElementId::Name(format!("{}-empty", self.id).into())).label(self.empty))
                .into_any_element()
        } else {
            let rows = shared.clone();
            let list = list(self.state.rows.list_state().clone(), move |ix, window, cx| {
                rows.row(ix, count, focused, window, cx)
            })
            .size_full();
            let mut body = div().relative().flex_1().min_h_0().child(list);
            if self.state.rows.first_visible() > 0 {
                body = body.child(
                    EdgeFade::new(FadeEdge::Top)
                        .length(px(FADE_LENGTH * m.scale))
                        .color(theme.table_head),
                );
            }
            body.into_any_element()
        };

        let inner = div()
            .flex()
            .flex_col()
            .size_full()
            .min_w(px(min_total(&columns) * m.scale))
            .child(header)
            .child(body);
        // shortcut: a plain sideways-scrolling div, with no scrollbar. `ScrollArea`
        // sizes its content with `min_h_full`, which leaves the rows no height;
        // upgrade when it can give its child the full viewport height.
        let scroller = div()
            .id(ElementId::Name(format!("{}-x", self.id).into()))
            .overflow_x_scroll()
            .size_full()
            .child(inner);

        let key_shared = shared;
        div()
            .id(self.id)
            .role(Role::Table)
            .aria_label(self.label.resolve())
            .aria_row_count(count + 1)
            .aria_column_count(columns.len())
            .track_focus(&self.state.focus)
            .tab_stop(true)
            .size_full()
            .overflow_hidden()
            .border(px(m.border_width))
            .border_color(theme.border)
            .rounded(px(m.radius_md))
            .focus_visible(|s| s.border_color(theme.focus_ring))
            .on_key_down(move |event, window, cx| key_shared.key(event, window, cx))
            .child(scroller)
    }
}
